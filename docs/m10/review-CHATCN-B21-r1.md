# CHATCN-B21 r1 QA (Claude): FAIL, 6 IMPORTANT

Each IMPORTANT finding was reproduced in one repro file (`repro_b21.rs`, since deleted). All 6 failed both plain and
with `GUI_COLD_CHECK=1`. Line numbers are as of the review. Fix #1, #2 and #4 first.

## IMPORTANT (fix all in r2, each with a test that fails without the fix)

1. **Layers panel: a drag in a scrolled tree drops the layer in the wrong place (class 24).**
   - Code path: `layers_panel.rs:782-784` takes `list_top` from the border box. `drop_at` (`:550-572`) walks 28 px
     rows from content row 0 and ignores the scroll offset, then `:1012` passes the row to `finish`/`place`.
   - Repro: 40 layers, `max_height(280)`, wheel down, then drag. The result is `Move { id: "l17", index: 5 }`; expected
     19.
   - Fix: hit-test in the space the rows are drawn in. Use the windowed list's scroll state (#2):
     `(y - top + scroll) / ROW`. Test a drop after a scroll.
2. **Layers panel: every row is mounted (class 13).**
   - Code path: `:792-793` puts `each` over every visible row. With 1000 layers, all 1000 rows mount.
   - Fix: `gui::list::virtual_each`, as `code/file_tree.rs` does. Rows are a fixed 28 px. Scroll the selected row into
     view.
3. **Version timeline: a thumbnail screen is built for every version (class 13).**
   - Code path: `version_timeline.rs:443` uses `each`, and `:567` calls `screen.render()` per row. 200 versions build
     200 screens.
   - Fix: window the list, or render thumbnails only near the viewport and show a placeholder elsewhere. Test with a
     build counter.
4. **The number field never follows its value again after typing and leaving with Tab (systemic: the panel rows, the
   box model, the device switcher W/H).**
   - Code path: `parts.rs:299` creates `editing`. `:417` sets it on any non-Tab key, including arrows and modifiers.
     The follow watch (`:300-304`) skips while it is set. Nothing clears it on blur.
   - Repro: type `5`, Tab, then the app sets 20. The field still shows "85".
   - Fix: on focus loss, commit edited text, otherwise resync. Set `editing` only when the text changes. Test the Tab
     and click-away paths in both users.
5. **Version timeline: ages are frozen at mount (class 18).**
   - Code path: `:293-299` reads `now` untracked in setup, or `clock::wall_time()` once, and `:596` uses that value.
   - Fix: a `Computed` over the `now` prop, else an owned one-minute `gui::clock` tick read in the binding.
6. **Layers panel: Tab walks into every row's hidden lock and eye buttons (class 10).**
   - Code path: the row actions are at opacity 0 (`:1105`), but the buttons (`:1118`, `:1131`) are always focusable.
   - Fix: take them out of the tab order (Cmd+Shift+H/L reach them), or reveal them on the row's `focus_within`.
     Keep a roving tab stop.

## PLAUSIBLE (fix where cheap, else file)

- Element picker: `select()` clears `pending`, so re-selecting the same element lets Cmd+L attach twice.
- Pending edits: Discard all (`:267`) has no in-flight guard.
- Version timeline: `comparing` is seeded once from the model (`:309`). Watch the model.
- Props read untracked in setup: `thumbnail_width` (`version_timeline.rs:566`), the device switcher's min/max width
  (`:378`), and the token kind in `other_token`.
- Schema diagram: `rows_table` reads the columns untracked (`:1161`), so a column rename keeps the old header.
- Theme token editor: an unparsable length shows `min`, and an unknown contrast shows a red verdict. Show both as
  unknown.
- Visual style panel: an uncontrolled edit survives a change of `element`.
- Layers panel: no double-click rename.

## NIT

- The `changed_keys` doc does not match the code.
- Box model units are `""`, so the value text lacks "px".
- Every theme slider is named "Value".
- `format_oklch` rounding nudges the other channels (sub-visible).
- No key to drop a pin note.
- `parse_oklch` drops alpha.

## Proposed failure classes

- "Hit test in the wrong space" (#1).
- "Edit mode without an exit on every path" (#4).

## Gallery

The gallery test binary (2.14 GB) fails to load: dyld cannot map the cache. This is filed as a CHATCN systemic issue
and is not counted against B21.
