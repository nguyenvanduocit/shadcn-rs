# R7-FIX round 1: release-blocking user bugs (engine lane, cap 3)

D162 is the RELEASE triage. Three issues stay on the release path because a user hits them, or because the threat model covers them. Read each in full with `python3 .claude/guard/guard.py issues R7-FIX`.

1. **Issue 197: Tab with no focus starts at the ring start.**
   - After the focused field blurs or is removed, Tab jumps to the first stop.
   - Browsers keep a sequential focus navigation starting point. See HTML §6.6.3 "sequential focus navigation starting point", and Ladybird `references/ladybird/Libraries/LibWeb/Page/EventHandler.cpp:3393`.
   - The next Tab continues from where focus was, or from where the removed node was.
   - Look at `crates/gui/src/focus.rs` around lines 1800–1810.
2. **Issue 206: an assistive-technology Click on a `label_for` node does nothing.**
   - Pointer clicks forward to the control (`interact.rs` 1597, 2370, 2636–2647). `InputState::act` → `press` runs only the node's own handler.
   - An AT Click (the AccessKit `Action::Click`) on the label must activate its control exactly as a pointer click does: toggle a checkbox, focus an input.
   - Use one path (class 26), not a second forwarding rule.
3. **Issue 37: a `virtual_each` still mounted after app code disposes its `ListState` fails the cold check.**
   - Disposal mid-flight is in the threat model (AGENTS.md).
   - The engine must stay correct, and the cold check must agree with live: either the list goes inert, or it faults with a name. It must never diverge.

## Engine lane

- **Research note** `docs/research-2026-12-01-r7-fix.md`. Cover how Chromium/Blink and Ladybird keep the focus starting point, and how AccessKit and peers forward a label's default action. Cite file:line from `references/`, and keep it short.
- **Red failure-class tests first**, one per issue. Classes:
  - 3: disposal mid-flight;
  - 26: one path;
  - plus the focus classes in `docs/failure-classes.md`.

  Show each test fails before the fix.
- **Generators:**
  - extend the dispatch or focus generator with blur, remove and Tab steps, and with AT Click on labels;
  - extend the list-window generator with a disposed `ListState` step.

  The referee judges each step against a cold rebuild. Show a broken variant fails.

## Claims and sequencing

- API holds `focus.rs`, `interact.rs`, `list/view.rs` and `list/virtual_list.rs` for doc comments, and is asked to finish and release them first.
- Start with the research and the red tests in new test files under `crates/gui/tests/`. Tell me the file names and I'll claim them.
- Ask me for the source files when your tests are red.

## Run

- Narrow tests, plain and with `GUI_COLD_CHECK=1`.
- `score.py --measure`: no rise.
- `tools/check.sh` when the tree is settled.

Write `docs/m10/r7-fix-r1-report.md`. Don't commit.
