TAB-AFTER-REF round 2 is verification only (engine lane): rerun the round-1 repros and confirm each fix. Do not hunt for new findings.

Rules are the same as `docs/m10/tab-after-ref-r1-review-brief.md`:
- Read-only, except ONE check file `crates/gui/tests/qa_tabafter_<tag>.rs` (Claude may use `repro_`), deleted after the runs.
- Run each check plain and with `GUI_COLD_CHECK=1`.

The items are in `docs/m10/tab-after-ref-r2-brief.md`:
1. **A reversed group places an external panel by its declarer.** Rerun Codex's `shift_tab_enters_external_panel_in_a_reversed_group` (in `tab-after-ref-r1-codex.md`) and Claude's forward-Tab repro (in `tab-after-ref-r1-claude.md`; expected order x2, panel, x1, owner). Check both directions. Confirm by reading that the splice and the group reversal now use ONE resolved Tab parent, and that the generator has reversed containers.
2. **Quadratic target validation.** Rerun Codex's counting check at 32/64/128 layers. Visits must be near-linear: the engineer reports 1,281 at 128, down from 20,864.
3. **NITs.** The leaving-vs-live carrier test is stronger, and `layers_alloc` has a bound case.

The engineer's notes are in the "Round 2" section of `docs/m10/tab-after-ref-r1-report.md`. Issue 189 (256 bytes per steady frame from the `LayerTodo` VecDeque, the same for fixed and bound targets) is filed with RELEASE and is out of scope here.

Allowed runs:
- `cargo test --locked -p gui --test tab_after --test layers --test layers_alloc --test focus_chain`
- `cargo test --locked -p primitives --test menus a_viewport_shows_the_open_panel_and_its_tab_stops_follow_the_trigger`
- your check file

If the shared tree does not build because of another task's files, say so.

Each item gets FIXED or NOT FIXED, with the run output. Write `docs/m10/tab-after-ref-r2-<tag>.md` (Claude: return the text). The verdict is PASS only if items 1 and 2 are FIXED.
