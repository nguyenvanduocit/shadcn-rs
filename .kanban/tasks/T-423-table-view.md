# T-423: TABLE-VIEW
> shadcn has table_body_view over gui::list::Views (D356).

- **priority**: medium
- **effort**: S

## Criteria
- [ ] shadcn has table_body_view over gui::list::Views (D356).

## Notes

- lane: normal
- status: parked
- round: 0
- note: Decided, not built.

### Open issues

- #253 (open, architectural) · 2026-12-02 · orchestrator · from APP · owner TABLE-VIEW: crates/shadcn/examples/app/data.rs:195: table_body_virtual windows visible row nodes, but the app must construct the dataset on mount and compute full sort/filter on the UI thread or build its own async adapter. No shadcn table adapter for background views. | 2026-12-26 triage: re-homed POST-RELEASE->TABLE-VIEW; read in the code at a96aefa3, still there
