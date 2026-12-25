# T-422: TOKEN-NO-STYLE-CHECK
> clippy keeps styling out of primitives (D355).

- **priority**: medium
- **effort**: S

## Criteria
- [ ] clippy keeps styling out of primitives (D355).

## Notes

- lane: normal
- status: parked
- round: 0
- note: Decided, not built: the clippy.toml of primitives and shadcn are still the same.

### Open issues

- #797 (open, architectural) · 2026-12-09 · orchestrator · from TOKEN-SPLIT · owner TOKEN-NO-STYLE-CHECK: Principle 'primitives carry no styling' has no machine check (AGENTS.md says review checklist only). A primitive receives a full gui::Div (e.g. primitives/src/tabs.rs Tabs::list(d: Div) -> Div, trigger, panel), so it can call .background()/.border_color()/.shadow() and nothing fails. Today primitives is clean: every padding/gap hit is geometry read for behaviour (popper.rs arrow_padding, hover.rs:67 padded_exit, scroll_area.rs:827, splitter.rs:1557, menu.rs:749). Options for the architect: (a) disallowed-methods for paint setters in crates/primitives/clippy.toml - cheap, but crates/gui/tests/component_lints.rs requires primitives' and shadcn's clippy.toml to be the same, so that rule must allow a primitives-only superset; (b) hand primitives a behaviour-only view (handlers, aria, focus, read-only geometry) instead of Div, so the compiler enforces it - larger API change. Pick one and record a Dnnn. | 2026-12-26 triage: re-homed architect->TOKEN-NO-STYLE-CHECK; read in the code at a96aefa3, still there
