# Research 2026-12-06: mygo (egoist/mygo, desktop apps in Go)

Peer: `references/mygo`, shallow clone of `main` at `e577a4d` (2026-12-04). Read: `README.md`,
`benchmarks/{README.md,results.json}`, `docs/ui/{performance,rendering}.md`, `ui/layoutcache.go`,
`internal/{pacing,inputlatency,idlemem,gpu,raster,scene,gamut,rope,wait,text}` package docs.
Not read: the webview/IPC half, mobile, plugins, widgets one by one.
This note looks for leads (our rule: study problems, not recipes). It is not engine-lane research for one task;
each lead names what it would feed. refx: areas `input`, `paint`, `layout`, `text`, `verify` now include mygo paths.

## What it is, and how fast it really is

A Go desktop framework: pages in the OS webview, or "native UI" (package `ui`) drawn by mygo on the GPU
(Metal, D3D11, GL, WebGL2) with the OS text stack (Core Text, DirectWrite, Pango; `internal/text`).
Its "fast, light" claim is against webview apps (Electron, Wails): one binary, ~32 MB idle, ~0 CPU idle.

Its own comparison (`benchmarks/results.json`, Apple M5, 5 runs, medians) does not put it first:

| scene | mygo | gpui-fast | gpui | egui |
|---|---|---|---|---|
| list 100k rows, CPU ms/frame | 2.71 | **1.46** | 2.54 | 2.13 |
| document reflow, CPU ms/frame | 4.92 | 3.04 | **3.03** | 6.04 |
| grid 600 cells, CPU ms/frame | 5.71 | 5.76 | 13.89 | **5.43** |
| startup ms | 173 | 163 | **157** | 163 |
| p99 / max frame gap ms (60 Hz) | 16.81 / 16.86 | **16.75 / 16.81** | 18.6 / 18.7 | 17.2 / 18.1 |
| idle CPU ms/s | 0.09 | 0.13 | 4.18 | **0.07** |

What it does well is pacing (p99 within 0.15 ms of the refresh) and idle cost, not per-frame work.

**Where it is structurally behind us.** The view function runs whole every frame, and the engine diffs, lays out
and places every element it built (`docs/ui/performance.md:31-38`). Controls apply input ImGui-style, so a
keystroke builds the view twice (`performance.md:73-78`). Its own numbers: one label of 3,000 rows changes in
11 ms, and a letter typed above 3,000 rows takes 17 ms (`performance.md:44-49`). Cost scales with elements
built, not with what changed. Run-once + node×phase invalidation (ADR-0026) does not have this limit; nothing
to borrow on the reactive side.

## Leads worth taking

### 1. Input-to-photon measured to the display, broken into parts (feeds R-latency, perf-DX)

`internal/inputlatency/main.go:1-40`, `measure_darwin.go:83-200`. A tool, not a test: one process per run,
window shown without activation, synthetic events injected through the main run loop at random phases of the
refresh (typing 60–140 ms apart, trackpad scroll of a million-row list every 4–12 ms, drag, pure animation, and
a GPU-heavy variant). It swizzles `-[CAMetalLayer nextDrawable]` and the drawable presents and reads
`presentedTime` (`measure_darwin.go:117-198`). Per run it reports mean and percentiles of event → on screen,
split into: waiting for the main thread (queue), handling, handle → present (tick wait, build+paint, drawable
wait), present → screen; plus how often `nextDrawable` blocked > 4 ms, share of refreshes with a new frame,
share of presented frames never shown. Medians across runs, alternating builds.

**Our gap.** `InputLatencies` (`crates/gui/src/window.rs:751`) records arrival → UI-thread pickup only. We have
`Stamp::Presented` in `crates/gui-display/src/ticks.rs:35` but no per-event chain to it. AGENTS.md puts
input-to-photon first among our goals, and we have no number for it. Proposal: a `gui-display`-side
measurement (unsafe stays in that crate) that tags each input with its frame id through UI → render → present
and reads the presented time; output as a `<NAME>-MEASURE`-style record (timings recorded, not gated, per D114).
Owner: performance-dx-lead.

### 2. Drawable count vs dropped frames at 120 Hz (feeds the present path)

`docs/ui/rendering.md:47-51`: with two drawables a 120 Hz display holds both often enough that frames wait and
some go undrawn; mygo keeps a third while animating and drops back when idle (cost ~4 B/px, 8 for wide colour).
We present with `desired_maximum_frame_latency: 1` (`crates/gui/src/gpu/mod.rs:790,831`). That favours latency,
but lead 1's "share of refreshes with a new frame" is the metric that would show whether we lose frames on
ProMotion. Decide by measurement, not by copying; the mygo trade (switch count with animation state) is the
candidate if we do. Owner: architect (present contract, ADR-0015).

### 3. Uncapped mode as a measurement switch (feeds bench)

`internal/pacing` (`MYGO_UNCAPPED`), `rendering.md:56-81`: frames present as soon as the last one did, so frame
rate shows the headroom of a scene rather than the display rate; idle still draws nothing. Our bench at display
rate cannot tell 2 ms from 12 ms per frame by fps. The platform table there lists the traps per OS (DXGI
`ALLOW_TEARING`, sync interval 0, resize stalls of seconds with queued uncapped presents on DWM, macOS
`displaySyncEnabled` off but window server still composites at refresh). Owner: performance-dx-lead.

### 4. Per-frame phase log incl. allocator and GC (feeds perf-DX)

`rendering.md:23-41`, `MYGO_FRAME_STATS=<ms>|all`: one line per slow frame with build (passes), layout, paint,
present, allocations and bytes, text layouts, GC. Zero cost when unset. We have the parts (phase timings,
`<NAME>-MEASURE` counts) but not a single app-side switch an app author can turn on in the field. Fits FIELD-REC
and the "agent-operated apps" goal. Owner: performance-dx-lead.

### 5. Windows present hardening (feeds the Windows backend when it lands)

`rendering.md` platform table, Windows row: `DXGI_PRESENT_DO_NOT_WAIT`, a present not taken in 100 ms moves to
another thread, `ResizeBuffers` off the main thread (one call held a frame ~1 s), paced while resizing. These
are failure reports, not recipes: each line is a stall they hit. Record as failure cases for the Windows
display backend in `gui-display`. Owner: architect.

### 6. Smaller items

- **Idle frees the frame** two seconds after the last one (`rendering.md:44-45`). Memory at rest; check what we
  hold idle (surface textures, atlases).
- **Hover read at paint, not build** (`performance.md:55-71`): their escape from full rebuilds. We get this from
  phase-scoped reads already; it confirms that hover must never invalidate build.
- **Layout cache found by comparison** (`ui/layoutcache.go:1-60`, `sameLayout` at :119) with a random-tree
  referee `TestLayoutCacheMatches` (`ui/layoutcache_test.go:348`), and a guard test that every new `node`
  field is classified as compared or volatile (`layoutcache_test.go:447-451`). That last trick is worth copying
  into our cold-check: a test that fails when a struct gains a field the referee does not compare.
- **Tests never sleep** (`internal/wait/wait.go:1-28`): wait on a condition, with a one-minute guard that is a
  bug report, not a timeout to tune. Matches our clock rule; useful wording for `docs/failure-classes.md`.
- **CPU raster by SDF matching the GPU shader** (`internal/raster`), dual-source blending for subpixel glyphs
  (`internal/gpu` doc), CSS Color 4 gamut mapping to P3 (`internal/gamut`), persistent AVL rope with byte/rune/
  UTF-16/newline sums like Zed's (`internal/rope`). Known techniques; references when we touch those areas.

## Not to borrow

- Full view rebuild each frame and the ImGui double pass (above).
- OS text stack: smaller binary, but glyphs and line breaks differ per platform, against our determinism and
  replay goals (ADR-0019).
