# K6 r2: fix brief (orchestrator, 2026-11-30)

Both r1 reviews FAIL:
- Codex: `docs/m10/k6-r1-codex.md`, which includes the repro test source.
- Claude: its report is copied below.

This is an engine-lane task, cap 3, now in round 2. Fix each item at its root, and give each fix a test that
fails without it. Where a test is a compile-fail case, the `.stderr` must name the scope mismatch.

## IMPORTANT

**A. A misplaced part still compiles (class 7). Both reviewers found it; this is the root of K6's contract.**

Paths that compile today:
- Every part is `IntoElement`, and `TabsTrigger::child`/`children`, `trigger_with(…, child)`, `TabsContent::child`
  and `SelectItem::child` accept any `IntoElement`. A trigger inside a trigger, a panel inside a trigger, and an
  item inside an item all mount. Their text leaks into the accessible name.
- `cx.list(..)` returns a plain `Div`, whose `.child` accepts a panel beside the triggers (Codex repro
  `misplaced_panel_compiles_and_mounts`).
- The list and content contexts are owned or `Copy`, so they escape the closure: a trigger can be built after the
  list returns (`trigger_can_be_built_after_its_list_returns`). Nothing ties a `TabsListCx` to one tabs instance.

Rule: a part can be placed only in its parent's slot. Make it so by type, not by a runtime check:
- A part is not `IntoElement`. Only the parent's slot (or the root that consumes the whole description) turns it
  into an element.
- A part's `.child` takes a content trait that parts do not implement.
- The list or content method returns the typed parent, not a `Div` that takes any child.
- A scope context cannot outlive its closure or cross to another instance. Use a branded, invariant lifetime
  (`for<'s> FnOnce(TabsListCx<'s, T>)`, the GhostCell/`std::thread::scope` pattern) rather than a runtime id.
  Read how those two do it and cite them in the research note.

Tests (trybuild, each `.stderr` names the mismatch):
- trigger-in-trigger, panel-in-trigger, item-in-item;
- panel beside the triggers in the list;
- trigger built after the list returns;
- an outer instance's list context used inside an inner instance.

Keep the three existing fixtures.

**B. A retained keyed tab cannot bind its label (classes 8, 9, 18; Codex 2, Claude M1).**

Where:
- `trigger(value, label)` makes fixed text at `tabs.rs:251`.
- `trigger_with`'s accessible name is fixed at line 256.
- A kept row gets new item data through its signal (`component/control.rs:84`), so renaming key 1 leaves the old text.

Rule: a required label is value-or-closure (the same `Into<Bound<…>>` shape element attributes use), so it can
follow item data, a locale switch, and so on. Apply it to both the visible text and the accessible name.

Test: Codex's `kept_row_rename_updates_the_tab_name`, which checks both the text and the a11y name. Also extend
the seeded permutation scenario so labels change while keys stay.

**C. A keyboard-focused tab keeps the old scheme's focus colour (class 18; Codex 3).**

Where:
- `trigger_look` snapshots `theme()` at `tabs.rs:354` and passes it to `focus_ring_on` (line 394).
- `focus.rs:47` switches between fixed colours.

Rule: the focus ring reads the theme in a binding. Fix it in `focus_ring_on` itself, so every caller is fixed: it
is shared, and the ports will use it. If `focus.rs` is outside your claim, claim it, since no other task holds it.
The scheme-switch scenario must drive keyboard focus.

Test: Codex's `focused_trigger_uses_current_scheme`, light→dark equal to dark.

## Also fix (cheap)

- **M2.** `ContentCx::group(|g| …)` lets `g.label` be called zero times (a `NodeRef` never set) or twice (one
  `NodeRef` on two nodes). Make it `group(label, |g| …)`.
- **M3.** `GroupCx` has no separator and no keyed `Lay` slots, so keyed rows stop working inside a group. Give
  it the same slots as `ContentCx`.
- **NIT.** `trigger("a", "")` gives an icon-only trigger with no name. Reject an empty label at the type, or
  document why not.
- **Thin shell.** Tabs have no non-generic core: `list_box` and `place_trigger` are generic over `T`. Move the
  styling and placement into a non-generic core, as select did.

## Rules

- AGENTS.md "Principles" applies.
- FIELD-REPLAY is working beside you, in gui field, app, window and compositor. S9B holds the style files. Do not
  touch theirs.
- Edit only with file edit tools; never `/tmp`. Format only your own files.
- Test only what you changed, plain and with `GUI_COLD_CHECK=1`. Then run `python3 tools/score.py --family slice`
  (not above 13) and `--measure`, then `tools/check.sh`.
- Do not commit. Write `docs/m10/k6-r2-report.md`: for each item, the root cause, the test (red before, green
  after) and the result. Then reply in a few lines.

---

## Claude r1 review (reviewer subagent; copied here because it could not write files)

**FAIL.**
- **IMPORTANT 1, class 7: a misplaced part compiles through `.child(impl IntoElement)`.**
  - Repro: `l.trigger("a","Alpha").child(l.trigger("b","Beta"))` gives tabs `[("Alpha Beta", true), ("Beta", false)]`.
  - A panel in a trigger gives `("Alpha Panel A", true)` and the panel has no name.
  - `c.item("a","Apple").child(c.item("b","Banana"))` gives two nested options with no names.
  - The same output appears plain and cold.
  - Cross-instance misuse is PLAUSIBLE, from the same root.
- **M1.** The label and the accessible name are fixed at setup. They should be value-or-closure.
- **M2.** `group(|g| g.label…)` is called zero or two times.
- **M3.** `GroupCx` has no separator and no keyed slots.
- **NIT.** An empty label compiles.
- **NIT.** Tabs have no non-generic core.

What passed:
- trybuild: the 3 fixtures, with the correct errors (E0271, E0599, E0061).
- Slice scenarios: shadcn 21/21 and primitives 7/7, plain and cold.
- Score: slice 13; 8 measures, 0 regress.
