# APP round 2: the sample app on the 0.1 API (the user, 2026-12-02)

The user has asked for the sample app now that 0.1 is released (D173, `f56323b9`). APP round 1 was built on
2026-11-30, before the family ports, K8 and the API freeze. D115 then parked it. The API round 2 helpers kept it
compiling through D165/D166. Its shape and its workarounds date from before 0.1.

**Goal.** A real app built only from `shadcn` that shows what 0.1 can do, and that is the first field-data source
(ADR-0040). It runs with `cargo run -p shadcn --example app`. It has a sidebar shell with these pages:
- dashboard: cards, chart, tabs, context menu;
- form: input, textarea, select, combobox, radio, checkbox, switch, slider, date picker, validation and submit;
- data: a table over 100,000 rows with sort, filter and a row dialog.

The header has the account dropdown, ⌘K opens the command palette, and toasts appear.

**Lane.** An app is a consumer, so the port-lane rules apply (D112).
- Edit only `crates/shadcn/examples/app/**`, the `[[example]] app` entry in `crates/shadcn/Cargo.toml`,
  `docs/m10/app-notes.md`, and the measure registration.
- Do not patch `gui`, `primitives` or `shadcn` src. A gap an app author hits is filed with `guard.py issue APP POST-RELEASE <class> ...`, with the file:line in the app and what the author had to write instead.
- Ask the orchestrator before touching any other path.

## Do

1. **Re-check every item in `docs/m10/app-notes.md` against the 0.1 API, and remove the workarounds 0.1 made
   unnecessary.** For each item, make the app use the 0.1 way, or keep the workaround and file it.
   - Bound props replace the `dynamic_view` remounts and `text_bound` sites (`shell.rs:203`, `shell.rs:231`,
     `form.rs:214`, `data.rs:279`). Input's invalid styling follows validation without losing focus.
   - Components are named directly: no named wrapper divs, and no `click_named` or `reveal` helpers in the tests
     if `Scenario` now covers them (issue 112 is owned by APP: verify its wrapper removals across combobox,
     switch, checkbox, select and the menus, then resolve it or file what is still broken).
   - `label()` activates its control.
   - The table's run-once windowed body comes from shadcn, not `gui::list::virtual_each`.
   - ⌘K works while a toast is up (issue 114 is fixed). Delete the test's wait and the static GPU mutex in
     `tests.rs` (issue 120).
   - Body arrays need no `.into_element()` on every item, if 0.1 allows that.
   - Use the date picker, validators, the chart's sizing and `command_dialog` from shadcn where they exist.
   - Props use D165 setters (`Props::default().x(..)`), not literals.

   Add a section "0.1 re-check (APP r2)" to `app-notes.md` with each item marked fixed, still hard (with its new
   issue), or not applicable.
2. **Field recording on (ADR-0040, `docs/field.md`).**
   - The app records a field report when `GUI_FIELD` is set, through `RunOptions::field` / `FieldConfig`, as an app
     author would wire it.
   - Add one scenario that records a session (navigate, type, submit), seals the report, replays it with
     `gui::field::replay`, and expects "reproduced".
   - Note in `app-notes.md` how hard this was to wire.
3. **Scenarios.** Every flow has a Scenario test (open, type, submit, sort, filter, navigate, close, the palette,
   toasts) that passes plain and with `GUI_COLD_CHECK=1`. Round 1 had 16; keep each assertion and add what is
   missing.
4. **An `APP-MEASURE` harness**, registered in `tools/measures.txt`, printing `APP-MEASURE <case>: setups n,
   unmounts n, bindings n, alloc n`. Cases:
   - navigating dashboard → form → data → dashboard;
   - typing one character in a form field;
   - sorting and filtering the 100,000-row table;
   - opening and closing the row dialog;
   - a steady frame.

   The harness asserts that navigation doesn't remount the shell, typing runs only that field's bindings, the
   table does no per-row work (allocations flat across the row count), and a steady frame has 0 bindings.
   Each assertion must fail if the property is broken (class 28): say how you showed it.
5. **Keep the app in the tree.** Commit the `[[example]] app` entry together with the app (the orchestrator
   commits after review). `cargo run -p shadcn --example app -- --smoke` runs headless.

## Run

- The app's tests, plain and with `GUI_COLD_CHECK=1`.
- `--smoke`.
- `python3 tools/score.py --measure` exits 0.
- `tools/check.sh`.

**Disk.** `/Volumes/Build` has only a few GiB free. Use the shared target, check `df -h /Volumes/Build` before
heavy builds, and stop and tell the orchestrator if it falls below 3 GiB.

Write "Round 2" in `docs/m10/app-notes.md`, or in a short `docs/m10/app-r2-report.md`, with what changed, the
issues filed and the commands run. Don't commit.
