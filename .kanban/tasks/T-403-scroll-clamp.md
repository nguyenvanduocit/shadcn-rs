# T-403: SCROLL-CLAMP
> A clamped scroller keeps its clamped offset when the content grows again, as Chrome does.

- **priority**: medium
- **effort**: S

## Criteria
- [ ] Scenario: Content shrinks and grows again
  - Given a scroller at 50 whose content shrinks until the most it can scroll is 20
  - When the content grows back
  - Then the offset stays at 20

```gherkin
Scenario: Issue #1217
  Given an open popper select of 1000 options
  When typeahead moves the highlight to an option below the list's end
  Then the option is whole inside the list, as it is in an item aligned select
```

```gherkin
Scenario: Issue #1226
  Given a right-to-left horizontal scroller inside a node that is dragged, scrolled part of the way
  When a finger pans it either way
  Then the pan scrolls it while it can scroll that way, and drags the node only at its edge
```

```gherkin
Scenario: Issue #1227
  Given a list a finger has panned to its top, not laid out again since
  When the finger turns back before the next frame
  Then the list scrolls by what the finger moved
```

## Notes

- lane: normal
- status: planned
- round: 0

### Open issues

- #1227 (open, minor) · 2026-12-26 · agent · from TOUCH-FEEL · owner SCROLL-CLAMP: crates/gui/src/interact.rs scroll_from computes a step from the offset as last laid out (s.pos), not from where its holder has it. A pan that reaches an edge and turns back with no frame between the moves reads as still at the edge, and the movement is dropped. Met by the test a_pan_is_handed_over_by_where_the_list_is_now_not_where_it_was_last_laid_out, where 10 px back down left the offset at 40. Older than D538.
- #1226 (open, minor) · 2026-12-26 · agent · from TOUCH-FEEL · owner SCROLL-CLAMP: crates/gui/src/interact.rs can_scroll_toward (line 518) reads the x of a pan as it is, while scroll_from (line 3841) negates it for a right-to-left container. In such a horizontal scroller inside a drag node, a user panning it can find the node dragged while the scroller could still move, or nothing dragged once it is at its edge. The handover of D538 reads the direction itself; the choice made as a pan begins does not. Read in the code at c6075e63, not reproduced.
- #1217 (fixed, minor) · 2026-12-26 · agent · from TOUCH-FEEL · owner SCROLL-CLAMP: crates/shadcn/src/select.rs select_typeahead_reveals_the_popper_option fails: after typeahead to Zebra the option's text is at 321 to 341 in a list that ends at 323, so 18 px of it are cut off. The item aligned twin passes. Test binaries built on 2026-12-25 and before fail the same way, so the pressed look (D534) did not cause it. | 2026-12-26 agent: T-447 makes both scroll buttons overlays. Both select_typeahead_reveals_the_ tests pass plain and cold through Zebra, arrows and page keys.
- #963 (open, minor) · 2026-12-11 · orchestrator · from HIT-TABLE-INCREMENTAL · owner SCROLL-CLAMP: Review r1 (Claude, out of scope): a plain scroller wheeled to 50 is clamped to 20 when its content shrinks, and goes back to 50 when the content grows again; Chrome keeps 20 (a clamp is a new scroll position, the old one is not remembered). Repro (Claude r1): Scenario with an overflow_y(Scroll) box whose content height is a signal; wheel to 50; shrink the content so max is 20 (offset shows 20); grow it back; the offset shows 50 again. Cause is likely the wanted position (ScrollHandle::wanted / state.scroll) kept unclamped while layout clamps pos per frame (layout/place.rs ~826 Range.clamp(want)). | 2026-12-26 triage: re-homed scroll->SCROLL-CLAMP; read in the code at a96aefa3, still there
- #953 (open, minor) · 2026-12-11 · orchestrator · from PLOT-HOVER-SCALE · owner SCROLL-CLAMP: Stale doc: crates/gui/src/events.rs WheelEvent::x/y (and DragEvent x/y) say 'in window pixels', but interact.rs builds them through Shown::to_node, so they are the node's own point with every ancestor scale and turn undone; this wording made issue 931 look plausible. Fix the doc comments. | 2026-12-26 triage: re-homed input->SCROLL-CLAMP; read in the code at a96aefa3, still there
