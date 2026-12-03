# STY-SHAPE: `Design` holds scales, switches and a registered residual (D186, 2026-12-03)

**Why.** The architect's review `docs/m10/design-shape-review.md` (read all of it; it is the spec) found that `Design`
is drifting toward encoding each theme: about half of the new part fields are cells of the two ladders ADR-0022
named (container density, row/inner padding) or derivations of existing roles, copied as per-component numbers.
Nova, maia and lyra are now committed (`8697936b`) with baselines; mira, luma, rhea and sera must not start until the
shape is fixed, or each will hand-write ~320 numbers.

**Goal.** A style sets about 45 scale numbers, about 25 structural switches, and a residual of registered part
fields, nothing else. Values all eight sheets share are written once, in the component.

## Deliver (the review's "Consolidation plan", steps 1–5)
1. `design::tests::shape` over `BUILT_PRESETS`: Shape is a gate now; Duplicate and Shared print a report (they gate
   from six presets). Plus `crates/shadcn/src/design/residual.tsv` (one row per `parts.*` leaf: path, upstream
   `cn-*` hook, eight upstream values, role/ladder tested against, decision id), checked by the test.
2. Delete the class D fields; add `Corner::down`, `Corner::inset(px)` and `Leading::Normal`; components apply the rules.
3. Add `Space` (container ladder keyed by vega's Tailwind step). Move class B leaves and `Density`'s component-named
   fields onto steps; leaves that leave the ladder become registered residuals.
4. Point class C leaves at `spacing` / `density.menu.item` steps or a named inset step.
5. Class E shape fixes; one struct per component and one handle group per component.
6. `score.py` rows `design-leaves`, `parts-residual`, `parts-unread` (recorded; `parts-unread` ratchets to 0), and the
   review checklist line in the reviewer role's checklist if it lives outside `.claude/` (else tell the orchestrator).

Upstream sheets: `crates/shadcn/verdict/react/.shadcn-ui/apps/v4/registry/styles/style-*.css` (pin `45bbf9ba`, D185).
Values for mira, luma, rhea and sera are read from those sheets for the residual table even though their presets
don't exist yet.

## Acceptance
- vega native PNGs byte-identical on every touched demo (run the vega pages you touch, `VERDICT_PORT=5710`);
- nova, maia and lyra verdicts at or above their committed baselines on the touched pages;
- `score.py --measure` exits 0 (no REGRESS), with `design-leaves` recorded before and after: run it once, at the end,
  when no other agent is measuring (ask the orchestrator first);
- a run-time switch across all four built presets still does 0 renders, 0 setups and 0 unmounts (scenario, plain and cold);
- `tools/public_api.py` snapshot updated for the `Design` API changes (no backward compatibility: update callers).

**Lane: port, cap 2, one Codex review.** Claims: `crates/shadcn/src` (design and the component files the moves
touch), `crates/shadcn/tests`, `crates/shadcn/examples/docs` (callers only), `docs/adr/0022-*.md`,
`docs/m10/styles-brief.md`, `docs/m10/styles-fields.md`, `tools/score.py` (the three rows), this brief.
`crates/chatcn` is another session's crate: if a `Design` change breaks it, update its callers minimally and tell the
orchestrator. Keep the tree compiling after every edit. Test narrowly (D106). Don't commit.

## Unread values removed in round 1

The orchestrator approved removing these ten stored values after the production reader scan. Reintroduce a value with a reader and a registered row when its component implements the treatment. The cells below follow the pinned React sheets, ordered Vega, Nova, Maia, Lyra, Mira, Luma, Rhea, Sera. A missing override inherits the base component rule.

| Former path | Upstream hook | Vega | Nova | Maia | Lyra | Mira | Luma | Rhea | Sera |
|---|---|---|---|---|---|---|---|---|---|
| `parts.alert.paragraph_gap` | `cn-alert-description` | `[&_p:not(:last-child)]:mb-4` | `[&_p:not(:last-child)]:mb-4` | `[&_p:not(:last-child)]:mb-4` | `[&_p:not(:last-child)]:mb-2` | `[&_p:not(:last-child)]:mb-4` | `[&_p:not(:last-child)]:mb-4` | `[&_p:not(:last-child)]:mb-4` | `[&_p:not(:last-child)]:mb-4` |
| `parts.check.filled` | `cn-checkbox` | `dark:bg-input/30 data-checked:bg-primary dark:data-checked:bg-primary` | `dark:bg-input/30 data-checked:bg-primary dark:data-checked:bg-primary` | `dark:bg-input/30 data-checked:bg-primary dark:data-checked:bg-primary` | `dark:bg-input/30 data-checked:bg-primary dark:data-checked:bg-primary` | `dark:bg-input/30 data-checked:bg-primary dark:data-checked:bg-primary` | `bg-input/90 data-checked:bg-primary dark:data-checked:bg-primary` | `bg-input/90 data-checked:bg-primary dark:data-checked:bg-primary` | `bg-transparent data-checked:bg-primary dark:data-checked:bg-primary` |
| `parts.close.sheet` | `cn-sheet-close` | `top-4 right-4` | `top-3 right-3` | `top-4 right-4` | `top-3 right-3` | `top-4 right-4` | `top-4 right-4` | `top-4 right-4` | `top-4 right-4` |
| `parts.command.item_in_dialog` | `cn-command-item` | `in-data-[slot=dialog-content]:rounded-lg!` | `in-data-[slot=dialog-content]:rounded-lg!` | `in-data-[slot=dialog-content]:rounded-2xl` | `in-data-[slot=dialog-content]:rounded-none!` | `in-data-[slot=dialog-content]:rounded-md` | `in-data-[slot=dialog-content]:rounded-3xl` | `in-data-[slot=dialog-content]:rounded-2xl` | `in-data-[slot=dialog-content]:rounded-none` |
| `parts.dialog.alert_glyph` | `cn-alert-dialog-media` | `*:[svg:not([class*='size-'])]:size-8` | `*:[svg:not([class*='size-'])]:size-6` | `*:[svg:not([class*='size-'])]:size-8` | `*:[svg:not([class*='size-'])]:size-6` | `*:[svg:not([class*='size-'])]:size-4` | `*:[svg:not([class*='size-'])]:size-8` | `*:[svg:not([class*='size-'])]:size-8` | `*:[svg:not([class*='size-'])]:size-8` |
| `parts.dialog.alert_media` | `cn-alert-dialog-media` | `size-16` | `size-10` | `size-16` | `size-10` | `size-8` | `size-16` | `size-16` | `size-16` |
| `parts.menu.min_width` | `cn-dropdown-menu-content` | `min-w-32` | `min-w-32` | `min-w-48` | `min-w-32` | `min-w-32` | `min-w-48` | `min-w-32` | `min-w-48` |
| `parts.sidebar.radius_scale` | `cn-sidebar-menu-button` | `rounded-md` | `rounded-md` | `rounded-lg` | `rounded-none` | `rounded-[calc(var(--radius-sm)+2px)]` | `rounded-xl` | `rounded-xl` | `rounded-none` |
| `parts.switch.thumb_small` | `cn-switch-thumb` | `group-data-[size=sm]/switch:size-3` | `group-data-[size=sm]/switch:size-3` | `group-data-[size=sm]/switch:size-3` | `group-data-[size=sm]/switch:size-3` | `group-data-[size=sm]/switch:size-3` | `no override` | `group-data-[size=sm]/switch:size-3` | `group-data-[size=sm]/switch:size-2.5` |
| `parts.switch.track_small` | `cn-switch` | `data-[size=sm]:h-[14px] data-[size=sm]:w-[24px]` | `data-[size=sm]:h-[14px] data-[size=sm]:w-[24px]` | `data-[size=sm]:h-[14px] data-[size=sm]:w-[24px]` | `data-[size=sm]:h-[14px] data-[size=sm]:w-[24px]` | `data-[size=sm]:h-[14px] data-[size=sm]:w-[24px]` | `data-[size=sm]:h-4 data-[size=sm]:w-7` | `data-[size=sm]:h-4 data-[size=sm]:w-6` | `data-[size=sm]:h-3.5 data-[size=sm]:w-6.25` |

Two more paths matched unrelated methods under the original reader scan. The receiver-qualified scan identified both. The orchestrator assigned their future readers to STY-SERA.

| Former path | Hook | Vega | Nova | Maia | Lyra | Mira | Luma | Rhea | Sera |
|---|---|---|---|---|---|---|---|---|---|
| `parts.alert.kind` | `cn-alert` | border | border | border | border | border | border | border | border, absolute 2 px start stripe |
| `parts.check.size` | `cn-checkbox` | size-4 | size-4 | size-4 | size-4 | size-4 | size-4 | size-4 | size-4.5 |

## Round 1 implementation and measurements

The four presets share the container `Space` ladder and the row inset roles. Each component reads the step it needs. The remaining component choices live together in one part struct and reactive group per component. The fieldset legend now reads a complete `TextRole`. Nested media and control corners use `Corner::down()` and the command input uses the approved `Corner::inset(px, theme)` form so a subtree's radius override participates.

| Measurement | Result |
|---|---|
| Maximum expanded design leaves per preset | 477 before, 456 after |
| Registered residual paths | 201, with no unread paths found by the production reader scan |
| Deterministic measurement | `tools/score.py --measure` exited 0, 75 cases, 0 regressions, 0 failed commands |
| Runtime switching | The mounted toggle retained its node, changed size, and recorded 0 additional component setups or unmounts in all four presets, plain and cold |
| Native output on 44 pages | All 264 demo images per style matched the pre-task renderer byte for byte, 1,056 across the four styles. All 754 Vega scripted page PNGs also matched. |

The 201 residual paths exceed the design review's 100–150 estimate. They count a complete `TextRole`, `Tone` or corner as one choice. The expanded inventory counts their named subfields. The registry records all eight upstream cells and the role tested, including where Rhea card spacing or Sera pagination breaks a match in the first four styles. Evaluate the spec's 40% spacing revisit condition when all eight implementations can be measured.

The shape test, affected unit scenarios and Maia item scenarios passed locally. The shape test checks the live registry in both directions against the built presets. Duplicate and shared-value findings are diagnostic at four presets. The shadcn all-targets check and clippy with warnings denied passed. The public API snapshot matches the pinned rustdoc output. The measurement run preceded the removal of two unread fields. A subsequent scoreboard run verified the final 456/201/0 inventory. Two STY-API follow-ups in the issue ledger cover the native Vega code-block and Vue number-field differences, and the ten upstream treatments without readers listed above.

### Browser comparisons and handoff

Using port 5710, the verdict captured 264 mapped demos per style in the light default theme. The totals below compare each demo to its committed floor.

| Style | At or above floor | Below floor | Could not score |
|---|---:|---:|---:|
| Vega | 262 | 2 | 0 |
| Nova | 264 | 0 | 0 |
| Maia | 263 | 1 | 0 |
| Lyra | 230 | 4 | 30 |

The pre-task binary and the final binary produced identical scores against the same saved Chrome references on all seven lower rows. Vega ANSI scored 97.6 against 97.7 and PreviousContext 63.8 against 69.5. Maia DataTable scored 59.6 against 74.8. The four Lyra floors are 100.0. CodeBlockHeight scored 99.4, CodeBlockHighlighting 99.2, ButtonGroupDemo 99.3 and ButtonGroupWithPopover 99.6.

Both binaries rejected the same 30 Lyra reference crops. They cover the card, 9 Formisch demos, 9 TanStack Form demos, 10 VeeValidate demos and NativeSelectInvalid. The browser captured all 30. Running `VERDICT_PORT=5710 crates/shadcn/verdict/run.sh --style lyra card` independently reproduced the card failure. Its exterior corner samples at (63,63), (1600,63), (63,729) and (1600,729) were RGB 230, 255, 230 and 255, respectively. The comparator requires three samples to agree.

The orchestrator accepted the native byte comparisons for this refactor and retained every committed floor. Guard issue **359** assigns the verdict discrepancies to STY-API. The guard supports four issue classes, so this row uses `minor` with `Verdict` in its description. Issues **356–357** cover the STY-API treatments above. Issue **358** assigns the Sera stripe and 18 px checkbox reader to STY-SERA. The captured reports are under `target/shadcn-verdict/{vega,nova,maia,lyra}`. Fixed-reference replays are under `target/sty-shape-*-fixed-*` and `target/sty-shape-lyra-unscored-before`.

Round 1 is ready for its independent Codex review. This handoff used the scoped all-targets shadcn build checks, clippy, public API verification, scenarios, and scoreboard. The full pre-commit script was not run for this uncommitted handoff.

The explicit `check.sh` shape-test step passed. Its shared-role allowlist checks the dropdown and select menu readers for `density.menu`. The public API writer regenerated the shadcn snapshot in `--write` mode with its crate list scoped to the claimed snapshot.

## Round 2 verification of the three review findings

1. The Rhea top-level link scenario reproduced at 40 × 40 before the fix. It now renders a 20 × 20 child at 40 × 32, using `parts.nav.link_padding = [10, 6]`. Inside a panel the eight insets are 8, 8, 12, 8, 8, 12, 8 and 12 px in registry order. Panel links apply that default before the caller's customization. A separate scenario verified Rhea's 8 px panel inset and an explicit 3 px override. Table cells and ordinary block-addon outer edges still share that inset. In Luma and Sera, the conditional `parts.input_group.block_edge` is 14 px. Scenarios verified the direct input, textarea and custom-content paths with facing borders at both ends. The four built presets retain their previous dimensions.
2. Both production toggle paths previously credited `parts.toggle.padding.xs` through an unrestricted `.get(...)` scan. The same reader query now returns no files for XS. It returns `toggle.rs` for small, default and large, through the exhaustive `ToggleSize` mapping used by standalone and grouped toggles. A generic `.get(mapped_key)` alone credits no size or variant. The supported sizes rendered at 100, 120 and 140 px with independent paddings of 50, 60 and 70 px. The XS field and registry row were removed.
3. The reviewer's `Spacing.probe: std::option::Option<f32>`, the qualified generic-container variant, a nested array and a component-prefixed field in a new scale each passed the old gate and made their negative tests fail. The new gate walks Rust types from `Design`, including structs, enums, generic arguments and type aliases. Each fixture now produces its expected rejection. A nested generic array alias also fails as expected. Whole-name matching permits `selected` and the shared-role allowlist names each reader. The parser uses the locked syn version as a dev dependency.

Applying the gate to all scales moved the switch off-fill and slider track-fill into their component parts. It also exposed two unread colour roles. Guard issue **360** records the STY-API follow-up. The pinned hook inventory below gives each background token, in light/dark order where the dark utility is explicit.

| Hook | Vega | Nova | Maia | Lyra | Mira | Luma | Rhea | Sera |
|---|---|---|---|---|---|---|---|---|
| `cn-dropdown-menu-separator` | border | border | border/50 | border | border/50 | border/50 | border/50 | border/50 |
| `cn-field-label`, checked descendant | primary/5, primary/10 | primary/5, primary/10 | primary/5, primary/10 | primary/5, primary/10 | primary/5, primary/10 | input/30 | input/30 | primary/5, primary/10 |
| `cn-questionnaire-choice`, checked | muted, muted | muted, muted | primary/10 | muted | primary/10 | primary/10 | primary/10 | primary/5, primary/10 |

All eight sheets use the pinned React drawer overlay's enter and exit fade. The four committed presets already enabled it. The drawer now applies it directly, and the Rhea note in `styles-fields.md` follows the React base. The orchestrator approved these removals, the panel API and the two new residuals.

The 19 focused tests and the four-preset mounted-toggle scenario passed plain and with `GUI_COLD_CHECK=1`. The 10 typed-part compile-fail doctests passed. All-target shadcn clippy passed with warnings denied. The pinned public API writer updated the claimed shadcn snapshot, and a second invocation verified it.

### Final measurements and Vega evidence

The one authorized round 2 `score.py --measure` run exited 0 after the last source edit. It recorded 75 cases, 0 regressions and 0 failed commands. Expanded design leaves went from 477 before the task to 456 after round 1 and 452 after round 2. The final registry has 204 residuals and 0 unread cells. All six gated interaction counters held or fell. The following non-gated measurements rose from the preceding samples in `docs/m10/measures.tsv`. The largest rise was 1.18%.

| Case | Increases, previous → final |
|---|---|
| Select close, 10 | instructions 2,356,370 → 2,367,860 |
| Select open, 1,000 | allocations 31,780 → 31,781 |
| Select close, 1,000 | instructions 157,799,000 → 157,849,000 |
| Tab change, not kept, 5 | allocations 352 → 354, bytes 133,411 → 133,612 |
| Tab change, kept, 500 | allocations 1,294 → 1,304, bytes 830,040 → 830,929, instructions 18,671,500 → 18,891,600 |
| Tab change, not kept, 500 | allocations 1,391 → 1,395, bytes 2,556,800 → 2,557,060, instructions 24,696,500 → 24,814,900 |
| Docs filter | allocations 29,885 → 29,895 |
| Docs dialog | allocations 3,758 → 3,760 |

For navigation-menu, table, input-group, toggle, toggle-group, slider, switch and drawer, all **31 native demo PNGs and 164 scripted PNGs** matched the pre-round-2 release renderer byte for byte. An independent comparison to the original pre-task renderer also matched all 31 demos and 150 scripted PNGs. That historical debug binary stops at the switch demo's Bluetooth snapshot before emitting the other 14. All 20 switch scripts matched between the two release renderers. Guard issue **361** records the debug repro.

A fresh Vega browser verdict on port 5710 captured and scored all 31 demos, with 31 at or above their committed floors. Its overall score was 98/100. The command exited 1 because DataTable scored 57.6, equal to its floor and below the runner's absolute FAIL threshold of 75. The report is under `target/shadcn-verdict/vega/navigation-menu+table+input-group+toggle+toggle-group+slider+switch+drawer`. The paired native captures are under `target/sty-shape-r2-{raw,vega}-{before,after}`. Round 2 is ready for independent verification.
