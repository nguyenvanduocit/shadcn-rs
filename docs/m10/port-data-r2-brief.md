# PORT-data r2: fix brief (orchestrator, 2026-11-30). This is the last round (cap 2).

The Codex review returned FAIL with 2 IMPORTANT findings (`docs/m10/port-data-r1-codex.md`). Each fix needs a test that fails without it, run plain and with `GUI_COLD_CHECK=1`.

Both findings belong to one class: the port's default styling either lost a default the legacy component had, or overrode the caller's style. Check the whole data family for that class, not only these two lines.

## 1. A vertical resizable group collapses to the handle's height

**The bug.** `ResizableCx::group` (resizable.rs:68) sets the direction but no size. The legacy `resizable_panel_group` filled its parent at 100% × 100%, as shadcn-vue's `ResizablePanelGroup` does (`h-full w-full`). The repro gives 1 px in a 200 px parent.

**Fix.** Restore the fill default, using a typed `Lay` fill or `size(pct(100))`. The caller's own size on the root must still win.

**Test.** A vertical 50/50 group in a 200 px parent: each panel is about 100 px, plain and cold. Also cover horizontal.

## 2. Mounting a table row overwrites the caller's background

**The bug.** `TableRow::mount` (table.rs:166) installs a background binding after the caller styled the row. The caller's background is lost both when the row is unselected and when it is selected.

**Fix.** Follow shadcn-vue's `TableRow`:
- the defaults are `hover:bg-muted/50` and `data-[state=selected]:bg-muted`;
- the caller's class merges over the base.

So the caller's background wins when the row is unselected, and the selected and hover state colours apply on top, as the variant classes do.

Apply the row's state background as the component's default under the caller's writes. GUI-RESTYLE (D143) is in the tree but not yet committed. If your fix depends on the tracked restyle, say so, because PORT-data must then commit after GUI-RESTYLE.

**Test.** A caller sets white:
- unselected shows white;
- selected shows muted;
- deselecting shows white again.

Run it plain and cold.

## 3. The class check

Grep the data family's `mount` and constructor paths for default style writes that come after the caller's, and for defaults the legacy component had but the port dropped. Fix each one found, with a test, or list it in the report with the reason it is fine.

## Rules

- Stay inside your claims. Run `cargo check` after each edit.
- Run only the touched targets, plain and cold: `structure`, `flow_data`, `data_parts` and `data_measure`. Then run `score.py --measure`.
- Run `run.sh` on the resizable and table demos against the Vega baseline.
- Add a "Round 2" section to `docs/m10/port-data-r1-report.md` and reply. Don't commit.
