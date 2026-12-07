# [guard:K4c r2] K4c fix, round 2 (cap 3)

## Round-2 review results
- Kept Opus: PASS. Both of its findings are FIXED.
- Kept Codex: 3 FIXED, 1 CHANGED. A key that becomes a duplicate in place, with the row count unchanged, is not reported.
- Fresh Codex: FAIL, 3 findings. Report: /tmp/m10/k4c-codexh-r2.md.
- Architect D033 settles D031. ADR-0026:297-305 is updated.

FIRST STEP: make every repro below a permanent test and show it failing.

## A. The duplicate-key check: implement D033 (kept Codex CHANGED + fresh Codex 3)
1. Replace the `keys_checked` gate and its resets with a debug-only effect owned by the list.
   - It reads `rows()` and every `key(i)` tracked.
   - It reports keys that two rows share, unless the window already shows that key twice. Read the window untracked for that test.
   - It reruns when anything it read changes, and never on scroll. Each run checks the whole source in one turn.
2. Keep `KEYS_CHECKED_MAX = 1 << 20`. Above the cap, skip the scan and report once that the source is too large to check whole.
3. Tests:
   - 10,000 rows, the last key changed in place to duplicate its neighbour: exactly one report for key 9998, count 2.
   - Fresh Codex `same_length_offscreen_splice`: 1,000 rows, `splice(999,1,1)` with the key changed to 998: 1 report.
   - A scroll-only frame does not rerun the check.
   - A source over the cap gets its one report.
   - A release build has no extra effect.

## B. The pin referee fires on a valid setter from a sibling's layout callback (fresh Codex 1, systemic)
- Repro `sibling_layout_updates_pin`:
  - two 1,000-row lists, settled;
  - list 1 gets an `on_layout` callback that calls `second.set_active(Some(900))` on its first run and returns true;
  - wheel list 1 by 8 px.
  - Result: list 2 panics at virtual_list.rs:2337 (`[]` vs `[900]`).
- Root cause: `check_pins` (:2282) assumes that "focus unchanged and window settled" means the plan is current. A legal setter changed the inputs after the plan was built.
- Fix: the referee compares only when the plan's input version equals the current version. Alternatively, it runs only after pending source updates commit.
- Keep `a_pin_input_written_untold_is_caught_at_layout` failing for a write that bypasses the setter. The referee must still catch that.

## C. Focus taken in the same turn as a splice loses its row (fresh Codex 2, systemic)
- Repro `focus_then_splice_in_one_turn`:
  - 10,000 unique keys, settled at the top;
  - in one action: focus row 3, `splice(0,0,1)` with count 10,001 and keys `i.wrapping_sub(1)`, then scroll to row 5000.
  - Expect `focused_row() == Some(4)`.
- Path: the splice maps the focus recorded by the PREVIOUS layout (pins.rs:70), which predates the focus event. It then clears the built positions (virtual_list.rs:2022) that the lookup at :1853 needs.
- Fix: before discarding the old positions, resolve the CURRENT focused child against its mounted position. Then carry that position through the splice.
- Also consider: is there any other operation that discards built positions while focus can be newer than the last layout? That includes reorder, set_rows, follow reset and jump. Close the class by having one "resolve current focus to a position" step that runs before any discard. Add one test per discarding operation, or a shared parameterised test.

## Paths and rules
- Same as round 1: your claim is list/ and tests/windowed_list.rs. Edit only with Edit/Write: no `cat >>`, no shell edits, not even on test files. No git writes. CARGO_BUILD_JOBS=4, one cargo command at a time.
- ADR-0026 is K4e's file. Put any "As built" notes in your report.

## Checks
- fmt (your files);
- clippy (report other agents' errors, do not fix them);
- gui lib list:: and component::, plain and with GUI_COLD_CHECK=1;
- windowed_list in release, perf compared with round 1;
- primitives select/listbox;
- revert proofs for A, B and C.
