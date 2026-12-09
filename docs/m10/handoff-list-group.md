# Handoff: LIST-GROUP (issue 697), engine lane

**Canonical: decision D278 and `docs/m10/design-2026-12-09-list-group.md`.** Where this brief and the design
differ, the design wins. Related standing decisions: D253 (SELECT-WINDOW), D266/D270/D274 (LIST-COORDS), D267/D271/
D273 (budgets), ADR-0021 (amended with a D278 paragraph), ADR-0048.

## Problem

In the windowed Select, an option's `described_by` reaches a hidden copy of its heading, but the option is not
inside its AccessKit group. The group node is the heading row itself and holds only the heading. Repro: the
SELECT-WINDOW r2 membership assertion on a 3-group Select.

## What to build (in order)

1. **Red tests first.** Write these and show each one fails on HEAD:
   - the group referee (design, "Tests" 1);
   - the Select containment test (design, "Tests" 3);
   - the failure-class tests in the design's table (classes 1, 2, 3, 4, 7, 8, 9, 13, 26).
2. **Data contract.** `ListRows::group_heading(row) -> Option<u64>` (default `None`).
   `Options::heading_of_row` in primitives, and `impl ListRows for Select` forwards it.
3. **Heading pins.** `plan`/`pins_for` pin the heading of `group(window.first)` and of each pinned row, in data
   order. `pin_rows` and `check_pins` include them. `plan`/`slots` take `&dyn ListRows`.
4. **One binding per row.** `virtual_row_place` replaces `virtual_item_position`. It writes the position and
   `Semantics.row_group { key(heading), heading }`. Bindings per built row must not rise.
5. **Projection in `access.rs`:**
   - `relist` collapses each contiguous run of one group into a synthetic `Role::Group` node,
     id `3<<62 | 1<<61 | hash(column id, heading key)`;
   - children: the heading first, then the members;
   - label: `text_within(heading row)`;
   - bounds: the union of its children's boxes;
   - no transform, no set size or position, no actions;
   - `groups: HashMap<NodeId, GroupKept>`, emitted in column order, dropped in the same update;
   - `differs_from` compares it;
   - in `patch`: a change to a row's group or box relists its parent, and a change inside a heading relists the
     heading's parent.
6. **Fault.** A non-contiguous group gives `RowFault "group-not-contiguous"`, from the debug whole-source check
   next to `check_keys`. Release builds group only the first run.
7. **Select (vertical slice).**
   - `Flat::heading_of_row`.
   - The heading row root becomes `Role::GenericContainer`, not `Group`.
   - Delete `describe_group`'s hidden copy and `described_by`.
   - Replace the `described_by` assertions with containment.
8. **Generator.** Extend the seeded list-window generator with the grouped model and the edits in the design
   ("Tests" 2). Referees: cold rebuild, `differs_from`, and the group referee. Show each broken variant (a)–(d) red.
9. **Measures.** Add grouped cases to `frame_slot_measure` (design, "Measure keys"). Send the first numbers to the
   performance-dx-lead, who sets the exact budgets. The ungrouped `shift_*` cases must not move.

## Acceptance

- The Select containment test passes plain and with `GUI_COLD_CHECK=1`, at 3 groups and at 10 000 options. It
  covers: heading scrolled out; Home, End, PageDown and typeahead across groups; the active row in a far group.
- The group referee passes on every generator step. Each of the broken variants (a)–(d) is shown caught.
- Shift inside a group: `access_sent == 3`, `placed` equal to the ungrouped shift, `offset_writes 0`, `rebases 0`.
  Crossing cases give constant counts across w5/w50/w500 and groups of 3/100. `group_wheel_visible` gives
  `(placed, offset_writes, access_sent) == (1, 1, 1)`. Kept groups stay bounded over a scroll-through.
- `score.py --measure`: no rise in setups, unmounts or bindings on existing rows. Select `options mount` and
  `select open/close` bindings do not rise.
- Verdict on the Select demos only: no pixel change expected (access-only change, plus a heading role that does
  not paint).

## Rules

- Minimal testing (D238): filter every test command to the tests you wrote or changed, plain and cold. No crate or
  workspace suites. Run `tools/check.sh <claimed paths>` before handing back.
- Engine lane: cap 3. Codex + Claude review. Round 1 hunts, later rounds verify.
- If the projection needs a change to the layout contract (row placement, pivot, extents), stop and ask the
  architect; do not widen the task.
- Out of scope, filed: issue 756 (`position_in_set` off by one against AccessKit's zero-based field), issue 757
  (Command/Combobox groups, port lane).
- Bridge rule: legacy-only defects go to K8.

## Claims (suggested)

- `crates/gui/src/list/virtual_list.rs`, `crates/gui/src/list/virtual_list/windowed.rs`,
  `crates/gui/src/list/virtual_list/windowed/tests.rs`
- `crates/gui/src/element.rs`, `crates/gui/src/access.rs`, `crates/gui/src/access/tests.rs`
- `crates/gui/src/layout/write.rs`, `crates/gui/src/layout/referee/frame_slot.rs`
- `crates/primitives/src/listbox.rs`, `crates/primitives/src/select.rs`, `crates/shadcn/src/select.rs`

## Round 1 report

Stopped at the path boundary before implementation. Issue 756 specifies a correction at the shared
AccessKit serialization point. Two integration tests outside the claim assert the old one-based raw
value: `crates/shadcn/tests/slice.rs:600` and `crates/primitives/tests/structure.rs:1133`.
`crates/primitives/tests/select_lists.rs:163` and `crates/gui/src/devtools.rs:1505` render that raw value
as a human-readable rank. Claim those four files to update the raw assertions and preserve the displayed
ranks, including the existing accessibility snapshots. The design also names `docs/engineering.md` for
the landing update, so it needs a claim if that update belongs to this round.

The handoff is the only edited file. No tests, broken variants, node counts, or scoped checks were run.
Issues 697 and 756 remain open.

### Round 1 continuation

The four additional claims above are in place. Added the Select containment assertion and changed the
Command slice assertion to expect a zero-based AccessKit position. Ran
`SHADCN_RS_AGENT=LIST-GROUP cargo test -p shadcn --lib a_group_is_named_by_its_label_and_a_separator_is_not_read`.
The containment test failed on the current implementation with “Apple belongs to group Orchard.”

The scoped check runs the release API snapshot check. D278 adds methods to two public traits whose
signatures are recorded in `docs/api/gui.txt` (`ListRows::group_heading`) and
`docs/api/primitives.txt` (`Options::heading_of_row`). Both snapshots need claims. Also claim
`docs/engineering.md` to cover the design's explicitly listed catalogue update at landing.

Stopped before production changes. The Command slice test, remaining failure-class tests, cold runs,
broken variants, node counts, and scoped checks are pending. Issues 697 and 756 remain open.

### Implementation report

- The list pins off-window headings alongside the ordinary row pins. AccessKit alone gets stable group
  nodes with the rendered heading text, ordered built children and content-space bounds. A single row
  binding publishes group membership and the existing rank. Select uses the group tree directly and
  has a listbox-wide set size. Issue 756 converts the one-based rank to a zero-based AccessKit index.
- Select separators authored inside a group stay in its display run and remain hidden from assistive
  technology. Between-group separators are ungrouped. This preserves the existing Select layout and
  keeps a separator between options from splitting their group.
- The independent consumer-tree referee and Select containment assertion failed before implementation.
  The final fixtures cover seeded scrolling, viewport resize, splices, moves between groups, live
  renaming, reset, layer visibility, nesting, panic recovery, late malformed data, re-entry and disposal.
  All four injected defects were caught and removed: missing heading pin, suppressed group delta,
  stale row-to-group position, and a group carrying its own set size.
- Per one-row shift inside one group, windows of 5, 50 and 500 recorded 3 accessibility changes,
  4 placements, 2 bindings, 0 setups, 1 unmount, 0 offset writes and 0 rebases in either direction.
  Crossing into a heading, leaving the last member, and entering a group upward recorded 7, 8,
  and 8 accessibility changes across windows of 5, 50 and 500 and groups of 3 or 100 display rows.
  The visible wheel step recorded 1 placement, 1 offset write and 1 accessibility node.
  Sampled jumps across the million-row fixture retained at most 2 groups and ended with 2.
- The Select slice measured 135, 499 and 499 mount bindings at 10, 1,000 and 10,000 options.
  Open and close each measured 3 bindings. The grouped benchmark uses a group larger than the
  window to isolate a shift whose two changed edges belong to one group.
- A separate retained-paint clip mismatch with a bound list height was filed as issue 758.
  The group referee resizes the scenario viewport to exercise resize.
- Updated the GUI and primitives API snapshots and ratcheted `tools/edgescan/allow.tsv`.
  The latter is the additional non-production path claimed during implementation.
- The focused GUI and Select tests, Command rank repro, primitive accessibility tests and frame
  measurements passed plain and with `GUI_COLD_CHECK=1`. The scoped `tools/check.sh` passed.
  Guard issues 697 and 756 are resolved. Changes remain uncommitted.
- The Select-only Vega verdict scored 100/100 across all three demos with 0.0% pixel difference.
  The verdict used the existing pinned reference trees and skipped their fetch and reset step.

## Round 2 report

- Select separates keyed record identity and explicit body revisions from the group declaration.
  The option survives moves between visible groups with 1 mount and 0 cleanups. Reordering
  the groups preserves their AccessKit IDs. Explicit dynamic body revisions still rebuild the body.
- A failing membership read leaves its row outside the group and keeps later healthy members
  in the same group. If the first window row fails, the next successful lookup can supply the
  off-window heading. A real ungrouped row still ends a run.
- Disposal requested during planning is deferred until layout can wake the list's readers.
  Teardown preflights and wakes readers before removing the list state. The next update retires
  the published group. The seeded referee now exercises a lookup failure, disposal from a far
  group lookup, and keyed body reuse during a move between groups.
- Removed the unused primitive Select `group` and `group_label` exports and updated
  `docs/api/primitives.txt`.
- All three review regressions reproduced in plain and cold mode before the fixes. Afterward
  the grouped GUI tests and `frame_slot_measure` passed in both modes. In-group shifts still
  recorded 3 accessibility changes, crossing steps 7, 8 and 8, and a visible wheel step 1.
- The six focused Select tests passed plain and with `GUI_COLD_CHECK=1`. Options mount kept
  135, 499 and 499 bindings at 10, 1,000 and 10,000 options, and open/close kept 3 each.
  The final scoped `tools/check.sh` passed. Changes remain uncommitted.
