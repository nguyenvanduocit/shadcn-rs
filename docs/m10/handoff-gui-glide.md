# GUI-GLIDE: handoff (engine lane, cap 3)

Owner: orchestrator. Engineer: Codex via paseo. Build key: `SHADCN_RS_AGENT=GUI-GLIDE`.

## Why this task exists

GUI-FX (commit 10ac59a6) landed issue 457 as `ScrollHandle::scroll_to_smooth`. The UI thread samples it before
layout on every frame (runs kept in `WindowWork` in focus.rs, plus a frame hook in app.rs). The recorded
architect decision **D244** (docs/decisions.tsv) and **design note §3a**
(docs/m10/design-2026-12-07-gui-gaps.md) specify a different design: `glide_to` runs on the **render
thread**, as a fling does. That design does zero UI work and no layout per glide frame. The GUI-FX handoff
left D244 out, so the shape that landed is wrong. This task replaces it, with no backward compatibility:
- remove `scroll_to_smooth`, the UI runs, and the app.rs frame hook;
- implement §3a exactly.

## Contract

Design note §3a is canonical. In summary:
- **API.** `ScrollHandle::glide_to(offset)` puts the target with a new generation (as `Move::Jump`
  does). The commit carries `Glide { from, to, start, duration }`.
- **Compositor.** The compositor moves the offset as a pure function of presentation time, like `Fling::at`
  (compositor/scroll.rs), and hands it on through `Accepted`. Expected cost: 0 UI bindings and 0 UI work per
  glide frame.
- **Curve.** Ease-in-out, with a duration that depends on distance (Chromium
  scroll_offset_animation_curve.cc:30-75, 200-270).
- **Retarget.** A retarget keeps velocity continuous (`UpdateTarget`). `scroll_to` jumps and ends the glide.
- **Input.** The reader's input on that scroller ends the glide where it is, and the input applies from
  there. Input on another scroller does not end it.
- **Clamp.** Re-clamp at each commit. If the target becomes unreachable, end at the new end.
- **Reduced motion.** With reduced motion on, `glide_to` behaves as `scroll_to`.
- **Determinism.** The presentation times come from ADR-0040 `obs` lines and from `clock::script` in
  Scenario.
- **Cold check.** The cold check reads the committed offset (ADR-0032).

Keep what GUI-FX r2 fixed, and keep each fix's test, ported to the new path:
- a late call on a handle whose window or scroller is gone is a no-op;
- an unmount mid-glide keeps the last presented offset;
- re-entry from a scroll handler, nested scrollers, and Fork mid-flight all behave correctly.

Out of scope: `VirtualList::glide_to_row`. File it as an issue.

## Rules

1. **Research.** Add a §3a note to docs/research-2026-12-07-gui-fx.md. Base it on the Chromium files the
   design cites and on our own Fling. Two peers are enough.
2. **Red tests first.** Write the tests listed in design note §3a and show them red first. That includes
   "0 UI bindings per glide frame" and "a steady glide frame has no UI redraw" as measure counts.
3. **Generator.** Extend the seeded scroll generator: interleave glide_to, wheel, scroll_to and content-end
   changes. Its referee recomputes offsets from the logged times.
4. **Testing.** Run your filtered tests plain and with `GUI_COLD_CHECK=1`. No full suites. Run
   `tools/check.sh <claimed paths>`. Update `docs/api/gui.txt`.
5. **Claims.** Claimed paths:
   - crates/gui/src/{scroll.rs, focus.rs, app.rs}
   - crates/gui/src/compositor/{scroll.rs, mod.rs, thread.rs, latch.rs}
   - docs/api/gui.txt

   Ask the orchestrator for more. Edit only with file-edit tools. No /tmp. No commit.

## Report

Write a short report and add an "r1" section here. It should cover:
- what changed;
- the red-before evidence;
- test counts plain and cold;
- the measure lines;
- the check.sh result.
