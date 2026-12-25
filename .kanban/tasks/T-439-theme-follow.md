# T-439: THEME-FOLLOW
> Every theme choice (menu colour, icon set, font) reaches the components.

- **priority**: medium
- **effort**: M

## Criteria
- [ ] Every theme choice (menu colour, icon set, font) reaches the components.

## Notes

- lane: normal
- status: parked
- round: 0

### Open issues

- #261 (open, long-term) · 2026-12-02 · engineer · from STY-FIELDS · owner THEME-FOLLOW: T1 font coverage: ThemeSpec accepts 24 font choices, but verdict/run.sh and its reference app provide matched font files for only Inter and Geist Mono. Add matched faces before claiming per-font verdict coverage. | 2026-12-26 triage: re-homed POST-RELEASE->THEME-FOLLOW; kept open, needs a run or a closer read to confirm
- #262 (open, long-term) · 2026-12-02 · engineer · from STY-FIELDS · owner THEME-FOLLOW: T1 menuColor: ThemeSpec parses four inverted/translucent combinations, but shadcn component defaults do not read Menu.inverted or Menu.translucent. Connect the intended menu surfaces and verify their appearance under the four choices. | 2026-12-26 triage: re-homed POST-RELEASE->THEME-FOLLOW; read in the code at a96aefa3, still there
- #263 (open, long-term) · 2026-12-02 · engineer · from STY-FIELDS · owner THEME-FOLLOW: T1 iconLibrary: IconSet supplies Close and ChevronDown in all five libraries, but dialog::corner_close constructs Icon::X and accordion and navigation menu triggers construct Icon::ChevronDown directly. Bind component-owned glyphs to the selected icon set and exercise a live library switch. | 2026-12-26 triage: re-homed POST-RELEASE->THEME-FOLLOW; read in the code at a96aefa3, still there
- #799 (open, long-term) · 2026-12-09 · orchestrator · from TOKEN-SPLIT · owner THEME-FOLLOW: Design groups that mix layout and paint (Design::field: padding beside fill/hover_fill/disabled_fill/invalid_border; Parts such as QuestionnaireParts parts.rs:88, ItemParts, BubbleParts, TraceParts, ComboboxParts) rerun their layout readers on a paint-only edit. Measured: crates/shadcn/tests/theme_reactive.rs a_paint_edit_in_a_mixed_group_lays_out_nothing (plain and cold) shows the padding reader reruns but the binding cutoff (gui::value Bound::eval) writes nothing, so layout.misses == 0 and placements == 0: no phase violation, cost is closure reruns only. Rationale recorded in ADR-0022 Reactivity. Act only on ADR-0022 'Revisit when: group signals show up in profiles' (e.g. live token editing over a large mounted tree): then split the hot group into geometry and tone parts. | 2026-12-26 triage: re-homed POST-RELEASE->THEME-FOLLOW; kept open, needs a run or a closer read to confirm
