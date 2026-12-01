# R7-FIX round 1 review (engine lane, cap 3)

Read first:
- `docs/m10/r7-fix-r1-brief.md`, the acceptance;
- `docs/m10/r7-fix-r1-report.md`;
- `docs/research-2026-12-01-r7-fix.md`;
- `python3 .claude/guard/guard.py issues R7-FIX`, issues 37, 197 and 206.

The changed files:
- `crates/gui/src/{focus,interact,access}.rs`
- `crates/gui/src/list/{view,virtual_list}.rs`
- `crates/gui/tests/{r7_fix,attr_label}.rs`

API added doc comments to focus.rs, interact.rs, view.rs and virtual_list.rs before R7-FIX took them, and those are out of scope. Use `git diff` and look at the code, not the comments.

Round 1 hunts. Later rounds verify only.

## Check

1. **197, the Tab starting point.**
   - After blur, Tab and Shift+Tab continue from the blurred node. After removal, they continue from the gap.
   - Check against HTML's "sequential focus navigation starting point" and Blink and Ladybird as cited.
   - Edge cases:
     - removal of the whole enclosing parent;
     - focus moved programmatically elsewhere and then blurred;
     - a focus scope or trap (dialog) opening or closing in between;
     - a node re-inserted at another index;
     - two windows;
     - the cold and fork paths.
   - Is the remembered position per window, and is it dropped when stale? Look for leaks.
2. **206, AT Click on a label.**
   - Advertising `Action::Click` and dispatching it go through one rule (class 26).
   - The result is the same as a pointer click on the label: a toggle, input focus, a disabled control, and a label nested in its control.
   - The label's own `on_click` runs in the same order as a pointer click.
   - No double activation.
3. **37, a disposed `ListState`.**
   - After app code disposes the state, the mounted `virtual_each` goes empty.
   - Live and cold agree at every step, including disposal inside an outer batch, then scroll and resize.
   - There is no panic, and no use of a disposed signal (class 19).
4. **Failure classes.**
   - Probe the classes the report names: 2, 3, 7, 8, 9, 11, 15, 19, 24 and 26.
   - Check that each generator's referee is independent of the live path, and that a broken variant fails.
5. **Measures.**
   - `score.py --measure` shows no rise.
   - The known non-R7-FIX failure is `content_measure` `code_stream_*`, API's D164 red test.

## Rules

- Read-only on source.
- PoC files: `poc_<tag>.rs` (Codex) or `repro_<tag>.rs` (Claude). Create them only with Write/Edit, and delete them before replying. No Bash file writes, no logs.
- Run narrow tests, plain and with `GUI_COLD_CHECK=1`.
- An IMPORTANT finding needs a code path and a repro that was run.
- Verdict: PASS or FAIL.
- Codex writes `docs/m10/r7-fix-r1-codex.md`. Claude replies in text.
