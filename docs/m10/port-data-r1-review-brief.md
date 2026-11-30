# PORT-data round 1: review brief (port lane, one Codex review, cap 2)

## Scope

The data family is moved to run-once, `Lay` and typed parts. All 22 data modules are ported. The work is uncommitted in the shared tree on master.

Read:
- `docs/m10/port-data-r1-report.md`, which lists the claims and the shared hunks;
- `docs/release-standard.md`, the C1–C10 checks for each component.

The family covers these components:
- accordion, breadcrumb, calendar, range_calendar, carousel, collapsible;
- pagination, resizable/splitter, scroll_area, sidebar, stepper;
- table, tree/file_tree, trace;
- the native_select live entries.

Engine changes are committed and are not in scope: GUI-ATTR-LABEL and BIND-COUNT. GUI-RESTYLE is in its own review.

## Report IMPORTANT findings only

An IMPORTANT finding is a bug the port added or made worse, with a code path and a repro that was run. Look for:
- **Lost state:** a remount that loses state, open, scroll or selection. Check accordion, collapsible, tree expand, carousel slide and sidebar collapse.
- **List cost:** per-row work in a long list. Check the virtual Tree, the table and the million-row tree.
- **Steady frames:** a redraw in a steady frame.
- **Cold mismatches:** a scenario that differs from its cold rebuild. Check carousel auto-height, resizable drag, the calendar locale and year-range change, and scroll_area.
- **Accessibility:** a stale `aria_current`, `aria_selected` or `aria_expanded`. Check pagination, Stepper, the table row, the tree item and the accordion trigger.
- **Behaviour:** a behaviour that reka or shadcn-vue has but the port lost. Compare against the shadcn-vue reference where cheap.
- **Measure regressions:** `setups`, `unmounts` or `bindings` rising in data_measure. The accordion floor is 3 bindings, 0 setups and 0 unmounts (D142).

Known and filed, so don't re-raise them:
- #210: the CarouselPlugin reference varies;
- #211: six dates.rs fixtures, being moved by PORT-form;
- #207: a virtual row wrapper.

## Rules

- Read-only: edit no source. No stash, restore, reset or clean. No /tmp and no other target dir.
- A repro goes in `crates/shadcn/tests/poc_codex_pd.rs` or `crates/primitives/tests/poc_codex_pd.rs`. Delete it before you reply.
- Run only narrow tests, plain and with `GUI_COLD_CHECK=1`. Use the touched targets: `flow_data`, `structure`, `data_parts`, `data_measure`, `calendar_heading` and `initially_open`.
- Verdict: PASS, or FAIL with the list of IMPORTANT findings. Note NITs briefly.
