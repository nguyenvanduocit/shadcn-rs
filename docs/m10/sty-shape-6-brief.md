# Six-preset Design shape

The six-preset gate reports 46 matches across 32 paths. Use the eight-sheet classification in [the Luma brief](sty-luma-brief.md) and verify it against the pinned sources. Follow D186. Consolidate confirmed shared values at their owning readers and preserve the public design intent of values with a demonstrated difference in Rhea or Sera. A finding based on equal role values must compare all eight semantic values, including compound typography and defaulted utilities.

Keep the production gate active. Demonstrate that it still rejects a genuinely redundant field and a wrong preset cell. Verify decoder coverage, run the affected scenarios plain and cold, and check the existing floors for changed component readers. Coordinate shared path claims with STY-LUMA after its measurement finishes. Record the consolidated fields, retained fields and their evidence here before review.

## Evidence before transfer

I reproduced the gate with `cargo test --locked -p shadcn --lib design::tests::shape -- --nocapture`. The real inventory checked 229 residuals and one role across six presets, then emitted 46 findings on 32 paths. The existing changed-cell test passed by rejecting Mira's 36 px control against the installed 28 px value.

I compared the 32 rows in the Luma brief with the named selectors in the eight React sheets at `45bbf9ba`, excluding commented-out rules. The D185 exception is NumberField. In the eight generated Vue NumberFieldInput components at `d1bf1b3a`, Vega alone has a shadow utility. Luma and Rhea include box-shadow in a transition property, which adds no resting shadow.

One correction to the Luma table affects the decoder. In [the Sera React sheet](../../references/shadcn-ui/apps/v4/registry/styles/style-sera.css#L780), all three peer selectors set text-sm, font-normal, normal-case and tracking-normal. The standalone label uses text-xs, font-semibold, uppercase and tracking-wide. Both have relaxed leading. The registry omits three effective peer overrides. Compare the fully resolved peer role to the standalone role, including case, weight, size, tracking, leading and font.

### Reader changes proposed

| Residual | Owning value | Evidence and implementation detail |
|---|---|---|
| CodeBlock small action inset | space.s2 | 8/6/8/6/6/8/8/8 px on both axes. |
| CodeBlock small title glyph | 14 px | Nova, Lyra and Mira inherit size-3.5 from the ordinary title. Five sheets set the same small override. |
| Command input start | spacing.inset | 8/8/12/8/8/12/8/12 px. Sera sets px-3 on the group and has no active inline-start addon padding. Apply the total once. |
| InputGroup XS button padding | spacing.gap.default_size | 6/6/6/6/4/6/6/6 px. Preserve the independent small button override and the residual XS height and corner. |
| Menubar and NavigationMenu trigger text | text.body with weight 500 | The two selectors have identical rules across eight sheets. Lyra uses xs and Mira uses xs/relaxed. Sera uses sm, medium, ordinary case and tracking. Update custom-role scenarios to mutate body and check propagation. |
| NumberField and Questionnaire shadows | elevation.control | Vega xs, seven shadowless. Remove the empty NumberField design group and accessor. Questionnaire has two readers of its shadow. |
| OTP separator | spacing.glyph.lg | Seven 16 px values and Sera 14 px. Mira's lg button overrides the default glyph to size-4. |

Keep the twenty other residuals enumerated as “Retain” in the [Luma evidence table](sty-luma-brief.md). Its Rhea/Sera counterexamples are per candidate role. Three further residuals require semantic comparison. Sera's inline label differs as above. Switch unchecked translation is 0 px for seven sheets and 1 px for Sera. The checked radio has an 8 px indicator in light and a 10 px dark indicator in Luma and Rhea, while Sera changes the treatment to a dot. The current Filled(f32) loses the dark diameter at the reader and the decoder.

### Gate correction proposed

Keep the built-preset decoder, complete path inventory and candidate enumeration. For each candidate equal across built presets, finish its vector from the unbuilt sheet cells and the pinned candidate role utilities. Compare typed, effective values. Use the same comparison for constants. A missing utility needs the path's actual inherited or default value. Missing evidence for a candidate must fail the gate and name the pair. Remove the note-based coincidence bypass. Register only the role evidence needed for comparisons, then validate it against the actual preset as each new preset lands. This avoids adding partial production presets or exceptions keyed by a finding. Exercise the production comparison with a genuine eight-way redundant field, a differing eighth value and the existing wrong-cell test.

## Implementation and verification

The nine residual leaves in the table above were removed from the public design, presets and residual registry. InputGroup keeps XS height and corner as separate fields and still uses the complete small-button override. The trigger readers derive the full body role at weight 500 and pass it through the existing inherited-text binding. The mounted test changes the body role to 19 px mono, relaxed, uppercase, widest and weight 700. Navigation and menubar take all those changes with weight 500, and the other tested roles keep weight 700. Changing tracking again reduces the width of the same mounted navigation label.

The production gate keeps the six-preset threshold. It checks 220 residual rows and 28 role rows, then compares candidates using all eight effective values. Removing the Sera difference from the attachments XS inset produced the expected constant and gap-role findings. Changing Mira's icon size cell from 7 to 9 produced the expected 36 versus 28 px error. A focused decoder test checks that the three Sera peers agree on the entire inline label role.

The shared-value comparison also reaches the existing InputGroup control inset beside an addon. Sera sets both inline edges to 8 px on `cn-input-group-input`. The other seven styles set both to 6 px on the enclosing `cn-input-group`. The decoder checks start and end agree before accepting the scalar.

The checked-radio scenario reproduced an 8 × 8 px dot in dark Luma where the pin requires 10 × 10. The filled treatment now carries a light and a dark diameter. The mounted indicator uses those values on scheme changes. D204's unchecked fill and border stay covered by their separate six-preset scenario.

The focused suite passed 32 tests plain and the same 32 with `GUI_COLD_CHECK=1`. This includes 22 library tests, all six tests in `style_residuals`, two initially mounted controls, the late questionnaire command flow and the CodeBlock body padding scenario. The former `scene.locate("CHOICE")` failed with TextNotFound after GUI-TEXTCASE. The repaired assertion finds the node with source exactly “Choice” and verifies its resolved Upper case. The component-count assertion still passes. The public shadcn snapshot matches the pinned nightly rustdoc renderer.

### Retained role differences

These are the twenty retained residuals from the initial report. The three additional paths requiring semantic normalization are documented above. Paths below are relative to `parts`. Every row in the [registry](../../crates/shadcn/src/design/residual.tsv) contains its hook and eight source cells. The matching [role rows](../../crates/shadcn/src/design/roles.tsv) name their own independent selectors.

| Residual | Difference from the candidate roles |
|---|---|
| alert.title | Sera uses 14 px semibold without the 12 px control's uppercase and widest tracking. |
| attachment.insets.xs | Sera uses 6 px. Its XS and SM control gaps are 4 px. |
| badge.text | Sera uses 10 px. The XS control is 12 px. Both are semibold, uppercase and widest. |
| card.spacing | Rhea uses 20 px and Sera 32 px. Both regular s6 steps are 24 px. |
| combobox.chip_padding_start | Rhea uses 6 px, with 8 px beside XS and SM button icons. |
| combobox.chips_inset | Rhea uses 4 px and Sera 0 px. Both s1.5 steps are 6 px. |
| command.corner | Rhea uses 3xl. Its modal caps the 4xl radius at 24 px. |
| drawer.shadow | Sera omits the shadow. Its modal uses md. |
| input_group.block_x | Rhea uses 10 px. Default and SM control padding are 12 px. |
| input_group.button_xs_height | Sera's input group button is 24 px and its XS control is 28 px. |
| input_group.inline_x | Sera has no inline padding. Its shared inset is 12 px and the LG icon inset is 20 px. |
| item.xs.inset_y | Rhea uses 8 px. XS horizontal control padding is 10 px. |
| popover.corner | Rhea uses 3xl while its dropdown popup uses 2xl. |
| select.trigger_end | Sera uses 0 px. Its shared inset is 12 px and the LG icon inset is 20 px. |
| sidebar.row_padding_x | Rhea uses 12 px while its shared inset is 8 px. Sera uses 12 px while its LG icon inset is 20 px. |
| toggle.joined_padding | Sera uses 24 px while its shared inset is 12 px. Rhea uses 8 px while its LG icon inset is 12 px. |
| toggle.padding.default_size | Rhea uses 10 px while its default and SM controls use 12 px. |
| toggle.padding.lg | Rhea uses 10 px while its LG control uses 16 px. |
| toggle.padding.sm | Rhea uses 10 px while its SM and default controls use 12 px. |
| trace.body_top | Rhea uses 8 px while its default control inset beside an icon is 10 px. |

### Visual floors

The final optimized gallery judged 64 demos per preset on CodeBlock, Command, InputGroup, InputOTP, Menubar, NavigationMenu, NumberField, Questionnaire and RadioGroup. Every light capture used the pinned React and Vue checkouts, the gallery's clock and time zone, and the default theme for that preset. All 384 expected demos were captured and scored.

| Preset | At or above floor |
|---|---:|
| Vega | 59/64 |
| Nova | 64/64 |
| Maia | 60/64 |
| Lyra | 62/64 |
| Mira | 64/64 |
| Luma | 64/64 |

Each of the eleven below-floor demos produced a byte-identical native crop when rerun with the preserved December 3 STY-API round 3 gallery against the same Chrome capture. Maia InputOTPFormDemo scored 0 against 95.2. The old and new native cards both measure 450 × 355 px against Chrome's 370 × 355. The smaller differences affect Vega CodeBlockAnsi, NumberFieldDisabled and QuestionnaireControlled/Progress/Skip, Maia QuestionnaireControlled/Progress/Skip, and Lyra CodeBlockHeight/Highlighting. Issue 467 records the existing misses. The reports, reference captures and control renders are under `target/sty-shape-6-verdict/`. All floor files retain their previous contents.

### Independent review

The Codex port review passed. Both SHAPE-owned guard issues (462 and 463) are resolved. The reviewer requested that missing sheet evidence identify both sides of the comparison. A production-gate fixture removes the `spacing.gap.sm` role row and confirms the diagnostic reads `missing sheet evidence for spacing.gap.sm compared with parts.attachment.insets.xs`. The final focused gate run passed all four tests, including the real inventory, duplicate-field rejection, wrong-preset-cell rejection and missing-evidence diagnostic.

Luma's single integrated measurement recorded 75 cases, zero regressions and zero failed commands. The inventory contains 478 leaves, 220 residuals and zero unread residuals. The original workspace check exited 1. Its production shape test passed and the scoreboard completed. The check reported formatting differences in GUI's input log, list view, reactive signal and reactive tests. It also caught disallowed index arithmetic in the test-only registry parser. That helper now takes the inclusive prefix length. The subsequent shadcn library-and-tests Clippy check with warnings denied exited 0, and all four gate tests passed again.
