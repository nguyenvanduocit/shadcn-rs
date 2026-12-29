# Following a signal to the screen and a pixel to its inputs

For historical reads, shader probes, detached layout, damage checks and
executable incident reports see [incident investigation](incidents.md).

Use `gui::devtools::Session` or `--inspect` in a headless app. In a running
app, attach to query the current node tree, subscriptions and logged reports.
GPU experiments run headlessly, keeping the extra work off a live window.
Use a synthetic or authorized session. Output can include labels and source locations.

## Walk both ways

The devtools swatch fixture binds a 40×30 rectangle's background to the
labeled boolean signal `on`. Run these commands in the same session, replacing
the names and coordinates with your own when using another view.

```text
checkpoint
set on true
explain signal on
explain node #swatch
explain change
explain pixel 40 40
explain impact on
explain frame 2
explain redraw 2
explain latency 2
explain allocation 2
verify incrementality
verify determinism
replay
```

* `checkpoint` keeps one projected scene, its glyph inputs and retained canvas.
  A later checkpoint replaces it. Clearing the frame log releases it. Only
  `set` in the example intentionally changes the app. An ordinary click also works.
* `explain signal NAME` joins logged writes with the current nodes whose
  trackers read the signal directly or via a computed value. Select `#ID` for
  ambiguous labels. `explain node SEL` goes the other way, with published node
  identity and the last logged repaint for each known chunk role. Trackerless
  source mounts, structural effects and indirect layout effects on other nodes
  can fall outside these queries. A missing reader leaves that link unknown.
* `explain change` compares actual canvas bytes, reports changed pixels,
  inclusive physical bounds and the first difference. It also counts changed
  display generations and lists writes still in the log. Changes in geometry
  or properties can change pixels while the display generations stay constant.
  Two canvas sizes are incomparable. A write in the interval supplies context.
* `explain pixel X Y [START [COUNT]]` takes integer physical coordinates at
  the canvas scale. It compares the retained image with a fresh GPU replay,
  omits each selected display item separately and rerenders. It reports items
  whose removal changes the pixel, their chunk, property state, baseline GPU
  encoding and current owner when known. The final full image must match again.
  The default page has 32 draws, the cap is 256. Follow the printed next
  command for other pages. Each omission costs a full draw and readback.
  Fully covered items or identical opaque layers can hide each other's effect.
  A world, data item or text mask is tested as a unit. A chunk encoding
  describes the replay renderer's segments, not device instruction history.
* `explain impact NAME` removes the body, overlay and scrollbar chunks of
  matching tracked readers together. This measures their visible contribution
  with the rest of the scene fixed. It cannot determine which individual
  property a signal changed. Use the checkpoint comparison to measure the
  result of a real action, including reflow.
* `explain frame [N]` and `explain redraw [N]` join per-frame records and
  repaint rectangles. When profiling recorded operations, root causes use
  the engine's first-mark attribution. Latency covers reported UI stages.
  Allocation counts depend on heap instrumentation. A missing measurement
  stays unknown. GPU damage and changed output pixel counts answer different
  questions.
* `verify incrementality` compares the retained GPU canvas with a fresh redraw
  of its projected scene. Use `GUI_COLD_CHECK=1` to also check UI rebuilds.
  `verify determinism` renders that scene on two fresh renderers.
  `replay` renders the stored checkpoint with its saved glyph tables, comparing
  every RGBA byte. A mismatch returns an error with the first differing
  coordinate. Replay refuses application GPU readback callbacks. Mutable custom
  rendering and unfinished canvas tiles may give a baseline mismatch.
  These checks describe the headless canvas before window overlays or scanout.

Use [field replay](../crates/gui/src/field/replay.rs) for recorded input,
mail and clock schedules across runs. Use [Metal reports](metal-simd.md) for
the separate synthetic presentation fixture. This in-memory checkpoint needs
neither a serialized app nor user pixels on disk.
