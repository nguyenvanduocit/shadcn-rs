# T-407: RTRACE-OWNER
> A reactive trace entry belongs to the window whose turn made it (D349).

- **priority**: medium
- **effort**: L

## Criteria
- [ ] A reactive trace entry belongs to the window whose turn made it (D349).

## Notes

- lane: normal
- status: parked
- round: 0
- note: Designed on 2026-12-11, not built.

### Open issues

- #61 (open, systemic) · 2026-11-27 · orchestrator · from K4f · owner RTRACE-OWNER: Narrowed from the 2026-11-27 K4f class-16 issue by D051: K4f moves RENDERED/BINDINGS/DUPLICATES per root; the reactive trace (reactive::take_trace, app.rs:1197) is still drained thread-wide by whichever pipeline draws next. Needs a reactive-core rule attributing a write to the writing turn's owner window (ADR-0034/0036); owner: reactive core / app.rs, not K4f. | 2026-11-29: RTRACE added to the ledger (D061). | 2026-12-05 owner: re-homed RTRACE->RTRACE: D219 ENGINE-FAULT triage: not fault/recovery; needs the reactive-core rule attributing a write to its turn's owner window (ADR-0034/0036) - a design change; stays with RTRACE | 2026-12-26 triage: re-homed RTRACE->RTRACE-OWNER; designed or proposed, nothing built at a96aefa3
