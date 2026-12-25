# T-421: API-UNIFY
> Compound parts, Bind, Styled and text have one form each (D354).

- **priority**: medium
- **effort**: L

## Criteria
- [ ] Compound parts, Bind, Styled and text have one form each (D354).

## Notes

- lane: normal
- status: parked
- round: 0
- note: Decided on 2026-12-11, not built.

### Open issues

- #473 (open, architectural) · 2026-12-04 · reviewer · from API-REVIEW · owner API-UNIFY: shadcn compound-part syntax fragmentation: four distinct patterns coexist across crates/shadcn/src (Parts<'s, Scope> in card/alert/dialog/popover; Cx + Vec<ScopedPart> + .finish() in tabs/select/accordion; flat .child() + use_context in dropdown_menu/command/table; imperative builder push in number_field/pagination) and four terminal conventions (.finish() in tabs/select, .build() in attachment/code_block, .into_div() in button/badge, implicit IntoElement elsewhere). Unify compound scope closures and remove redundant .finish()/.build() tails. | 2026-12-26 triage: re-homed POST-RELEASE->API-UNIFY; read in the code at a96aefa3, still there
- #474 (open, systemic) · 2026-12-04 · reviewer · from API-REVIEW · owner API-UNIFY: shadcn control Bind and Styled inconsistency: (1) Bind<T> is positional in tabs/select/accordion/collapsible (requiring Bind::default_value for uncontrolled) vs builder methods (.model/.checked/.default_*) in checkbox/input/slider, while date_picker(model) in form.rs takes Into<Model<Option<CalendarDate>>> without uncontrolled Bind; (2) Styled vs .class(|d| ...) and manual forwarding diverge across wrappers (Button uses macro_rules! forward!, TableRow hand-forwards child/on_click/key/named, Checkbox uses .class instead of impl Styled). Standardize Bind, Styled/Fluent, and wrapper forwarding. | 2026-12-26 triage: re-homed POST-RELEASE->API-UNIFY; kept open, needs a run or a closer read to confirm
- #475 (open, architectural) · 2026-12-04 · reviewer · from API-REVIEW · owner API-UNIFY: gui/shadcn layout and text DX ergonomics: (1) crates/shadcn/src still mixes CSS Display::Flex (~180 sites) with typed gui::row/column/stack (~50 sites), and Lay lacks a concise shorthand when all children are hug; (2) gui::text (fixed) vs gui::text_bound (closure) are split functions instead of accepting IntoValue<String, M> like Styled setters. Consider unifying gui::text via IntoValue and adding ergonomic hug-list helpers for Lay. | 2026-12-26 triage: re-homed POST-RELEASE->API-UNIFY; read in the code at a96aefa3, still there
- #798 (open, minor) · 2026-12-09 · orchestrator · from TOKEN-SPLIT · owner API-UNIFY: Event-handler forwarding is hand-copied per component: shadcn/src/button.rs:155-232 forward! macro re-declares ~30 Div methods (key, focusable, aria_*, on_click, on_key_down, on_drag, on_wheel, ...); 5 shadcn files define their own on_click. Each new wrapper component will copy and drift from this list. Want one shared mechanism (a trait the wrappers implement once from their inner Div, or a behaviour view they expose) so every styled wrapper exposes the same handler/aria surface. Port-lane DX; performance-dx-lead owns the API shape; must keep the generic-edge rule (closure boxed once in Div). | 2026-12-26 triage: re-homed API->API-UNIFY; read in the code at a96aefa3, still there
- #800 (open, minor) · 2026-12-09 · orchestrator · from TOKEN-SPLIT · owner API-UNIFY: Layout spacing in Design is spread over three overlapping groups (design.rs: spacing: Spacing = control padding ladder, space: Space = Tailwind-step container spacing, density: Density = menu padding only) plus field.padding beside parts.field_layout (FieldParts group_gap, legend_margin). A component author cannot tell where a new gap belongs. Name each group by one meaning (or merge space and density) before the API freeze; there is no compatibility to keep (D116). | 2026-12-26 triage: re-homed API->API-UNIFY; read in the code at a96aefa3, still there
