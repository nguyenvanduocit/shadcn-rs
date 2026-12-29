# Searching the renderer peers

From the checkout root with Git, Python 3 and [refx](https://github.com/nguyenvanduocit/refindex) on PATH, run

```sh
python3 tools/peers.py sync
python3 tools/peers.py status
python3 tools/peers.py index --embed
python3 tools/peers.py research presentation "IOSurface layer reuse"
refx peers "DebugCanvas" -a provenance -r skia
refx peers "invalidation" -a provenance -r blink --tests
refx peers "indirect draw" -a simd --no-tests
refx stats
```

The [lock file](../tools/peers.lock) pins the repository name, GitHub slug,
full revision and sparse paths. Sync fetches a single revision for missing
trees. Existing trees are checked in place. To expand a slice use
`git -C references/NAME sparse-checkout add PATH`, add that path to the
manifest and index again. Check upstream moves before updating a revision.
Use a new empty location for a fresh sync if an existing checkout is modified.
Git may fetch missing blobs when inspecting files outside the slice.

Both `references` and `target/refindex` may point at a larger local volume.
Neither goes in git. Index without `--embed` for lexical and symbol search.
Embedding can resume after interruption. The first semantic search or rerank
may fetch model weights. The project's MCP entry runs `refx connect`.
Project configuration lives in [refx.toml](../refx.toml). Clear overrides
such as REFX_REFS, REFX_HOME and REFX_CONFIG when querying this checkout.

| Area | Entry points |
|---|---|
| presentation | Chromium cc, Viz and CA layers, Blink input, WebKit scrolling and remote layers |
| metal | Dawn native Metal and Tint MSL, GPUI Metal, Flutter Impeller, Skia Graphite |
| simd | SwiftShader Reactor and Pipeline, AMD FidelityFX, Microsoft MiniEngine and indirect draw, Vello shaders |
| render_graph | Filament frame graph, Granite, Bevy render and core pipeline |
| provenance | Skia DebugCanvas, Blink paint invalidation, Flutter display list, Chromium cc tests |
| incident | rr, Perfetto, RenderDoc, Tracy, Chrome DevTools, React, Solid DevTools, Differential Dataflow, Salsa, LLVM llvm-reduce, Hypothesis, FoundationDB |
| paint, input, layout | Servo paint and layout, Zed editor integration, GPUI, Flutter, Chromium |

Blink is indexed via `references/blink`, a link into Chromium. This bypasses
refx's general exclusion of third_party while keeping upstream line links.
Zed and GPUI have separate pinned revisions. Check Zed Cargo.toml when
investigating the exact GPUI revision used by that build.

The research command prints separate results for implementation and evidence.
It resolves each hit to a local range and a GitHub permalink. Verify the
test's assertions and follow issue links. Sparse snapshots contain only a
subset of upstream tests and no complete issue history. A missing result
may mean the file moved, lives outside the slice or failed an index filter.
Read upstream licenses before importing code. Never run untrusted peer tooling
as part of research.
