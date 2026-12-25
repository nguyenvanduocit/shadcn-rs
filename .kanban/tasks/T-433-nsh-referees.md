# T-433: NSH-REFEREES
> List referees at fractional scales, in the accessibility tree and for rows kept alive.

- **priority**: low
- **effort**: L

## Criteria
- [ ] List referees at fractional scales, in the accessibility tree and for rows kept alive.

## Notes

- lane: normal
- status: parked
- round: 0

### Open issues

- #556 (open, long-term) · 2026-12-05 · orchestrator · from NSH-RESEARCH · owner NSH-REFEREES: Steady-frame check at fractional scales (1.25, 1.5, 2.625): a scroll by whole pixels must leave chunk hashes of unscrolled content unchanged and a 0.5pt rule must keep a pixel. nsh resent 460-1000 mount items/frame instead of 3 from half-pixel rounding. Candidate MEASURE harness. See docs/research-2026-12-05-nsh.md lead 4. | 2026-12-26 triage: re-homed POST-RELEASE->NSH-REFEREES; kept open, needs a run or a closer read to confirm
- #557 (open, long-term) · 2026-12-05 · orchestrator · from NSH-RESEARCH · owner NSH-REFEREES: List window referee: recycled rows must not appear in the AccessKit tree, focus traversal or agent selector results; compare a11y tree with a cold rebuild at millions of rows. See docs/research-2026-12-05-nsh.md lead 6. | 2026-12-26 triage: re-homed POST-RELEASE->NSH-REFEREES; kept open, needs a run or a closer read to confirm
- #558 (open, long-term) · 2026-12-05 · orchestrator · from NSH-RESEARCH · owner NSH-REFEREES: List window: a row holding focus, an open overlay or a text-selection end must stay bound when scrolled away, with its neighbours so Tab reaches them (class 10 for lists); add a generator move and referee. See docs/research-2026-12-05-nsh.md lead 7. | 2026-12-26 triage: re-homed POST-RELEASE->NSH-REFEREES; kept open, needs a run or a closer read to confirm
