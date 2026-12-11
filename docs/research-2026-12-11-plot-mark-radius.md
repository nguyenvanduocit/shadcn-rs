# Research: tracked corner radii on plot bars (PLOT-MARK-RADIUS, issue 362)

Contract: a bar mark (`gui::chunk::plot::bars`, GPU data chunk, ADR-0018) takes a radius per corner, readable
through a tracked reader so a mounted chart changes it by repainting its chunk (no setup, no remount, no per-bar
node), drawn by one instance per bar as before, and hit-tested by the same shape it paints.

## What the reference (D185) asks for

- shadcn React bar examples: `chart-example.tsx:31-32`, `chart-example-axis.tsx:39-40`,
  `chart-example-legend.tsx:48-49`, `chart-example-tooltip.tsx:45-46` (all under
  `crates/shadcn/verdict/react/.shadcn-ui/apps/v4/examples/radix/`) give `<Bar radius={4} />`: every corner.
  `chart-demo.tsx:154` gives none: square bars. The registry charts use a number for grouped and horizontal bars
  (`references/shadcn-ui/apps/v4/registry/new-york-v4/charts/chart-bar-multiple.tsx:65-66` radius 4,
  `chart-bar-horizontal.tsx:51,69` `layout="vertical"` radius 5) and an array for stacks
  (`chart-bar-stacked.tsx:67-75`: the lower series `[0, 0, 4, 4]`, the upper `[4, 4, 0, 0]`).
- Recharts 3.8.0 `es6/shape/Rectangle.js:30-62` (`getRectanglePath`, the reference's own renderer under
  `crates/shadcn/verdict/node_modules/recharts`): a number rounds all four corners; an array is
  `[tl, tr, br, bl]` walked from `(x, y)` clockwise, each clamped on its own to
  `maxRadius = min(|w| / 2, |h| / 2)` (:32). The walk is signed (`ySign`, `xSign`, :33-34) and `Bar.js:615-618`
  gives a bar below its base a negative height from its value end, so radius `[4, 4, 0, 0]` rounds the value
  end of a bar above the base and of a bar below it alike: the array names the corners of a bar standing on its
  base, and a bar hanging below is its mirror image.

## Peers

- gpui-component `crates/base/src/plot/shape/bar.rs:165-172` (`Bar::corner_radii(impl Into<Corners<Pixels>>)`),
  :188-220: the bar is a `fill(Bounds, bg).corner_radii(..)` quad with screen corners
  (`Corners::all` for uniform, a `Corners` for "just the tip end",
  `crates/story/src/stories/chart_story/chart_story.rs:504-512`). The radii are not mirrored for a bar below its
  base (:190-191 take `value.min(base)` as the top), so tip-only rounding rounds the base end of a negative bar.
  GPUI's quad clamps radii to half the short side in its shader.
- nsh `crates/nsh-base/src/plot/bar.rs:22-60` (`BarCornerRadii`, `all(r)` or named corners, converted from
  `Corners`), the same screen-frame rule as gpui-component. Its radii are a reactive `Prop` (:276), read in the
  draw closure (:660-700), which records one `RoundRect` path per bar: tracked, but a change re-records every bar.
- prismsdk `crates/prism-ui/src/charts.rs:1154-1164`: a scalar `bar_radius` and a `bar_corners` mask
  (default top), a mask rather than radii per corner.

## Rule adopted

- Radii per corner as the shared `gui::style::Corners` (the type a node's `radius` takes, as gpui-component and
  nsh take their `Corners`), named on a bar standing above its base; a bar below its base draws them mirrored
  top to bottom (Recharts' signed walk). This keeps one description right for grouped bars (a number), stacked
  ends (an array per series) and negative values, where the screen-frame peers round the wrong end.
- Each corner clamps on its own to half the bar's short side (Recharts :32, GPUI's quad): a 1 px bar of
  radius 4 is a 1 px bar with half-pixel corners, not a blob. Radii below zero or not a number are zero.
- Tracked: the radii are a reader on the mark like its width and offset, resolved into the chunk's parameter
  words when the plot draws, so a change rewrites the 48-byte style uniform and nothing per bar.
- Hit testing mirrors the shader's per-corner shape (`BarGeometry::contains` beside `bars.wgsl`), as it already
  did for far corners.

## Gap and what it avoids

No peer gives a tracked radius on a retained GPU bar series: gpui-component rebuilds its quads each paint, nsh
re-records a path per bar when its radius prop changes, and Recharts re-renders the SVG path per bar. The project goal (a mounted chart of many bars changes its corners with
no per-bar work) is met by keeping the radii in the mark's parameter words, not in per-bar data. The failure the
mirror rule avoids is gpui-component's: tip-only radii on a bar below zero rounding its base.
