# GPU work per frame: batching, draw order, overdraw, uploads, layers (peer research B)

Date 2026-12-11. Research only: no source changed, nothing built. Feeds task GPU-PEER-BENCH (the same scenes in
GPUI and gui on this Mac). Line numbers are as of the working tree on this date.

User-visible goal (AGENTS.md "Ambition"): lists of millions of rows, charts of millions of points and zoomable
canvases at display rate, with low input-to-photon latency and low energy. The GPU side of that is: few draws,
little overdraw, near-zero upload on a steady or incremental frame, and no offscreen pass that a peer avoids.

Peers read: GPUI (`references/gpui`, commit 4ad1a22), WebRender (`references/webrender`), Skia Graphite
(`references/skia/src/gpu/graphite`), Flutter Impeller (`references/flutter/engine/src/flutter/impeller`), and wgpu
(`references/wgpu`) for what the API offers. The earlier note `docs/research-2026-12-10-gpui-bounds-tree.md`
already covers GPUI's BoundsTree and the draw-order question; it is summarised here, not repeated.

## 0. Our frame in one paragraph

A chunk is encoded once into `u32` records (`crates/gui/src/gpu/record.rs:1-33`: 11 kinds in one uber "quad"
pipeline, 32-108 bytes a record) kept in a `Words` arena diffed against a CPU mirror (`gpu/words.rs:1-6`). The
frame is drawn into a persistent canvas texture, only inside the damage rectangles, each a scissored part of one
render pass (`gpu/frame.rs:17-22`, `frame.rs:2131-2188`, `frame.rs:3614-3646`). Ops merge only when adjacent and of
the same pipeline and bind group (`gpu/mod.rs:2525-2537`); the encoder skips redundant `set_pipeline` /
`set_bind_group` (`frame.rs:3700-3770`). An unchanged frame submits nothing (ADR-0016 l.108). Counters for every
GPU call exist in `Drawn` (`crates/gui/src/scene.rs:986-1060`: `draws`, `pipeline_sets`, `bind_sets`, `damage`,
`uploaded`, `atlas_bytes`, `layers`, `layers_kept`, `folded`, `gpu` timestamps).

---

## 1. Batching and draw order

### What each peer does

- **GPUI.** The scene is rebuilt every frame. Each primitive gets `order = 1 + max order it intersects`, or shares
  that order when the kinds allow (`references/gpui/crates/gpui/src/scene.rs:220-249`, `max_shared_kind`
  `scene.rs:466-484`). `Scene::finish` sorts each kind's vector by `(order, texture)` (`scene.rs:306-324`), and
  `batches()` walks orders then kinds (`scene.rs:372`, `scene.rs:593-800`, sort at `scene.rs:633`). Each kind is its
  own pipeline (`gpui_renderer_wgpu/src/wgpu_renderer.rs:1724-1736`: every batch sets its pipeline and instance bind
  group), and each atlas texture is its own bind group (`wgpu_renderer.rs:1738-1766`), since atlas pages are separate
  1024² textures (`gpui_platform_apple/src/metal_atlas.rs:15-17`, `metal_atlas.rs:257-292`). Measured in zed#66810
  (cited in our 12-10 note, section b): 20 -> 4 batches at startup, 22 -> 6 with a selection.
- **WebRender.** Batches are keyed by shader, blend mode and textures. An alpha primitive searches back through all
  batches for a compatible one and stops at the first batch whose rectangles intersect it
  (`references/webrender/gfx/wr/webrender/src/batch.rs:359-421`, the break at `batch.rs:384-392`). Opaque
  primitives go to a separate list that looks back only 10 batches (`batch.rs:466-512`,
  `renderer/init.rs:239`), because the depth buffer, not order, keeps them right. Many specialised shaders
  (brush, text, quad strategies `quad.rs:223-264`), so batches split by shader more than ours.
- **Skia Graphite.** Each draw gets a `CompressedPaintersOrder`: opaque draws are ordered by the depth buffer, and
  only draws that read the destination ask the `BoundsManager` for the most recent overlapping draw
  (`references/skia/src/gpu/graphite/Device.cpp:1984-1989`; hybrid brute-force-then-grid manager tuned at
  `Device.cpp:517-536`). The draw list is sorted by a 128-bit key (order, disjoint stencil set, render step,
  pipeline, uniform and texture binding) (`draw/DrawList.h:139-205`), so draws of one order are clustered by
  pipeline then bindings. A 2026 variant, `DrawListLayer`, searches backwards for a compatible layer instead of
  sorting (`draw/DrawListLayer.h:73`).
- **Flutter Impeller.** No reordering: each entity is appended to the current pass in painter's order
  (`impeller/display_list/canvas.cc:2427-2470`) and draws on its own. Depth is used for clipping (clip depth
  `canvas.cc:1419-1431`, `canvas.cc:1776-1787`), not for batching.

### What we do

- One uber pipeline for quads, glyphs from the atlas, images, layers, masks, shadows, gradients, reads
  (`record.rs:23-33`), so kind changes never split a batch. Splits come from a pipeline change (quad, path, Slug
  curve glyphs, fill; `frame.rs:3700-3770`) or an `Extra` bind group change: each image, layer, mask or read texture
  (`gpu/mod.rs:796-805`, bound at `frame.rs:3711-3731`).
- Atlas pages are one texture array, so all glyph pages share one bind group (`gpu/atlas.rs:1-9`). GPUI splits per
  page.
- No reordering: adjacency only (`gpu/mod.rs:2525-2537`). D341 chose not to build reordering unless a judged demo
  shows more than 2x.
- DRAW-BATCH-MEASURE (`docs/m10/draw-batch-count-handoff.md`, "MEASURE"): shadcn pages draw 1-10 calls in the
  canvas pass and every one is at its floor. Only the reviewers' synthetic pages exceed it: `apart` 2.0x, `mixed`
  3.0x (curve text from Slug interleaved with atlas text). `avatar` is 10 draws, floor 10: one bind group per image,
  which no reorder can merge.

### Where a peer is better, and why

- **Images.** GPUI puts every image up to 512 px into a shared atlas texture
  (`metal_atlas.rs:25-29` `DEDICATED_TEXTURE_THRESHOLD`, `metal_atlas.rs:270-284`), so N avatars are one draw. We
  give each image its own texture and bind group (`gpu/mod.rs:949` `images`, `gpu/chunks.rs:635`
  `Extra::Image(image_key(source))`), so N visible avatars are N draws. That is the one place our floor itself is
  high (`avatar`: floor 10). Two fixes are open: pack small images into the RGBA colour atlas (we already have
  one), or bind every image through a binding array. wgpu exposes `TEXTURE_BINDING_ARRAY` on Metal when
  argument buffers are tier 2 and MSL is 3.0 or later (`references/wgpu/wgpu-hal/src/metal/adapter.rs:1440-1449`).
  We require no such feature today (`gpu/contract.rs:203-209`).
- **Draw order.** Peers that reorder (GPUI, Skia) rebuild their order every frame. On shadcn pages we are already
  at the floor, so reordering buys nothing measured. The risk against retained chunks is in the 12-10 note,
  section (f) "Second-order".

### Adoption risk

- Images in an atlas lose clamp-to-edge sampling: they need a gutter or a shader clamp to the slot. They also lose
  any future mipmaps (ADR-0011 "Revisit when"), and they put eviction pressure on the colour atlas (8 pages max,
  `atlas.rs:1-9`).
- A binding array adds a feature requirement. lavapipe and older Intel Macs (tier 1) need the per-image fallback,
  so both paths must stay correct.

### Measure in GPU-PEER-BENCH

- `draws`, `pipeline_sets`, `bind_sets` per frame (ours: `Drawn`). For GPUI, count `scene.batches()` (public,
  `scene.rs:372`) plus 1 for the opaque pass. Each batch is one draw and one pipeline set
  (`wgpu_renderer.rs:1734`, `1759`).
- Scenes: an avatar list (50 visible rows, image plus two lines of text); a mixed page (cards, icons, text, a small
  chart); a zoomed canvas with text labels. In the zoomed canvas, glyphs under a non-translation transform go to
  Slug (`gpu/mod.rs:2489-2491`), which interleaves pipelines.

---

## 2. Overdraw and opaque culling

### What each peer does

- **GPUI.** First, an opaque prepass. Every quad that is a solid opaque rectangle with no rounding and no border
  (`gpui_platform_apple/src/shaders.metal:73-77`) is drawn front to back with depth write
  (`shaders.metal:451-472`, the reversed index at `:458`; `metal_renderer.rs:749`, `866-900`). The normal quad pass
  culls those quads (`shaders.metal:86-90`). Every later batch is then depth-tested at the depth of the quads before
  it (`metal_renderer.rs:750-770`). The depth texture is memoryless on Apple GPUs, so it has no backing store
  (`metal_renderer.rs:849-856`). wgpu does the same: depth cleared and discarded (`wgpu_renderer.rs:1449-1456`),
  then the opaque pass (`wgpu_renderer.rs:1464-1469`). There is no damage: the whole window is cleared and drawn
  every frame (`wgpu_renderer.rs:1440-1446`).
- **WebRender.**
  - Opaque batches are drawn front to back with depth write, then alpha batches with the depth test
    (`renderer/mod.rs:3083-3120`). A large occluder opens a batch on top (`batch.rs:476-487`).
  - Rounded primitives are split into a nine-patch: corner segments are masked and the inside is drawn plainly
    (`quad.rs:240-245`, `quad.rs:1078-1130`).
  - At composite, picture-cache tiles hidden by opaque tiles in front are culled and their native surfaces freed
    (`tile_cache/mod.rs:1107-1131`; `composite.rs:1862-1900`, `is_tile_occluded`). Opaque tiles are composited
    without blending (`renderer/composite.rs:507-515`).
- **Skia Graphite.**
  - A painter's depth per draw with a GREATER test lets opaque draws reorder freely (`draw/DrawOrder.h:80-86`).
  - An anti-aliased fill whose inside is plain also records a non-AA "inner fill" one depth step above, which
    occludes its own AA draw and everything under it (`Device.cpp:1951-1970`).
- **Impeller.**
  - An opaque entity is drawn with `kSrc` (no blending) (`canvas.cc:2435-2438`). On Apple's tile-based GPUs this
    lets hidden-surface removal skip it.
  - An entity that covers the whole target in a solid colour becomes the pass's clear colour and is not drawn
    (`canvas.cc:2440-2460`).

### What we do

- No depth buffer: `depth_stencil: None`, one sample (`gpu/mod.rs:1446-1447`).
- One occlusion rule. Per damage part, the last root-level chunk whose first item is an opaque axis-aligned rect
  covering the whole part hides everything before it. That rect is written with blending off (`Op::Fill`)
  (`frame.rs:2137-2180`, `opaque_over` at `frame.rs:4016-4036`, the fill pipeline at `frame.rs:3759-3769`). That is
  Impeller's clear-colour collapse, per damage rectangle.
- Damage scoping removes most overdraw in steady and incremental frames. A hover redraws one chunk's rectangle
  (ADR-0016 as built: 1 chunk, 36 B, 29 044 px).

### Where a peer is better, and why

- **Full-redraw frames: a resize, the first frame, any frame whose damage is the viewport (see section 4 for
  scroll).** Every chunk under the damage is drawn back to front and blended. A dialog body over a page, cards
  stacked on a card, a list's opaque row backgrounds over the list background: none of these hide anything from us
  unless they cover the whole damage part. GPUI, WebRender and Skia stop those hidden fragments with depth, and
  Impeller with `kSrc` plus the hardware's hidden-surface removal.
- **Granularity.**
  - Chunk-level CPU culling (skip a chunk whose rect lies inside a later opaque rect in the same state) is cheap,
    and fits retained chunks. WebRender's large-occluder rule and tile occlusion are the same idea.
  - A per-pixel depth prepass saves partly hidden fragments. It needs a per-instance depth that is monotonic in
    draw order.

### Adoption risk

- **Depth.**
  - Our instances are index-buffer slots handed out by a free list (`frame.rs:2835-2838`, `words.rs`). Paint order
    is the order of the ops, not the order of the slots, so `instance_index` cannot be the depth the way GPUI's
    quad index is. Depth needs a per-draw base (an immediate or dynamic offset per op), or a per-frame order buffer
    (an upload per instance drawn, against the retained design).
  - Damage parts load the canvas (`LoadOp::Load`), so depth would be cleared per pass. A transient depth texture
    costs nothing on Metal (`TextureUsages::TRANSIENT_ATTACHMENT`, `references/wgpu/wgpu-types/src/texture.rs:195-206`,
    memoryless at `wgpu-hal/src/metal/device.rs:604`).
  - The cold check must also cover the depth path: a wrong depth is a missing pixel, not a slow one.
- **Chunk culling.** It must respect clips, transforms and effects (like `opaque_over`, root state only) and
  reach-expanded rects (shadows extend past the box).

### Measure in GPU-PEER-BENCH

- Overdraw factor: the sum of drawn primitive areas over the damage pixels. We have `damage` but no drawn-area
  counter. Add one before the bench (measure only).
- `Drawn.gpu` (timestamps) on full-redraw frames: a window resize drag, a 1k-row data table page, and a dialog over
  a dashboard. GPUI's timestamp queries are at `wgpu_renderer.rs:1436-1440`.
- GPU power: `powermetrics --samplers gpu_power` over 10 s of each scene. Energy is in the Ambition.

---

## 3. Uploads and memory

### What each peer does

- **GPUI.** Every frame writes the whole scene's instances. On Metal it uses a pool of 2 MB shared-storage,
  write-combined buffers (`metal_renderer.rs:60-71`, `:100`, `:113-117`), returned to the pool by a completion
  handler (`metal_renderer.rs:540-556`): zero-copy on unified memory. On wgpu it calls `queue.write_buffer` per
  primitive kind each frame (`wgpu_renderer.rs:1843`), growing the buffer when it is full (`wgpu_renderer.rs:2046`).
  Atlas: etagere per 1024² texture, a new texture when full (`metal_atlas.rs:257-292`), explicit `remove`, and tile
  frees deferred until frames in flight end (`metal_atlas.rs:70-110`).
- **WebRender.** Frame data goes in per frame. Rasterised content is retained in picture-cache tiles of 1024x512
  (`tile_cache/mod.rs:79-83`) invalidated per dependency (`tile_cache/mod.rs:399-402`). Box shadows and blurs are
  render tasks kept in a cache (`box_shadow.rs:267`, `render_task_cache`).
- **Skia Graphite.** The `DrawBufferManager` maps a buffer or copies through a transfer buffer, whichever the
  hardware supports, for data rewritten every recording (`buffer/BufferManager.h:246-249`). It sub-allocates from
  large reusable buffers (`BufferManager.h:44-60`) and keeps a static manager for data that never changes
  (`BufferManager.h:501-510`).
- **Impeller.** Offscreen render targets come from a cache that keeps any texture unused for fewer than N frames
  and hands it to any request with a matching descriptor (`impeller/entity/render_target_cache.h:14-18`). MSAA 4x
  offscreen where supported (`entity/contents/content_context.cc:539-541`).

### What we do

- **Instances are retained.** Records and index spans live in `Words` arenas with CPU mirrors. Only the words that
  differ are written, as dirty spans joined within 64 words (`words.rs:22`). Past 15% dirty, the buffer is written
  whole (`words.rs:1-6`), through `queue.write_buffer` (`words.rs:161-353`). Fixed-size arenas grow by a GPU copy
  into a buffer twice the size (`arena.rs:1-5`, `arena.rs:55-70`). A steady frame uploads 0 B. A hover uploads
  36 B (ADR-0016 as built). This is far ahead of GPUI's whole-scene upload per frame.
- **Per-frame tables.** Slug instances, path clips and gradient stops are uploaded per drawn frame
  (`frame.rs:3318-3345`). Paths go through a 4 MiB `StagingBelt` (`gpu/path.rs:451`, `path.rs:543`,
  `path.rs:1024`). Data chunks append (`crates/gui/src/chunk/runtime.rs:115-121`).
- **Atlas.** One texture array of 1024² pages, up to 8 each for mono, colour and LCD. A full atlas adds a page by
  copying every page into a texture array one layer longer (`atlas.rs:136`). At the most pages it empties the page
  worth least, `hits / (1 + age)`, never one read by a kept chunk (`atlas.rs:1-9`).
- **Layers.**
  - A layer is kept per effect while used in the last 120 frames and within 64 MB (`frame.rs:108-111`,
    `end_layers` `frame.rs:3296-3312`), sized in 128 px steps (`frame.rs:898-902`).
  - A layer is reused only by the same effect at the same size (`frame.rs:2787-2790`). Any other case creates a
    new texture and bind group (`gpu/mod.rs:2107-2111`). There is no pool by size across effects, although
    ADR-0011 says "pooled".
  - Backdrop reads use two ping-pong scratch textures grown in 256 px steps (`read.rs:347-358`, `read.rs:557-560`).
- **AA.** Analytic everywhere, with one sample (`gpu/mod.rs:414`, `1446-1447`, `1578`): area coverage for
  rectangles, a signed distance for rounded boxes, compute coverage for paths (ADR-0017), and Slug for curve
  glyphs. GPUI also uses one sample (`wgpu_renderer.rs:707`, `1603`). Impeller pays for 4x MSAA.

### Where a peer is better, and why

- **Layer textures.** Impeller's render-target cache reuses a texture across owners by descriptor. Ours creates a
  texture and bind group whenever an effect is new or changes 128 px size class: a popover, tooltip, dialog or
  toast opening. That lands on the frame the user is waiting for (input-to-photon).
- **Upload path.** GPUI writes instances straight into shared memory on Apple Silicon. We go through
  `write_buffer` (a staging copy inside wgpu). At our sizes this does not matter, except perhaps for a whole
  rewrite of a big data chunk. wgpu offers `MAPPABLE_PRIMARY_BUFFERS`
  (`references/wgpu/wgpu-types/src/features.rs:445`) if a profile ever shows the copy.
- **Atlas growth.** Growing copies every page (O(pages) GPU copy, once per growth); GPUI's per-texture pages need
  no copy but cost a bind group per page. Ours is the better trade for batching. No gap.

### Adoption risk

- A layer pool: a texture taken from the pool must be cleared before use. Layer passes clear already. A backdrop
  layer must not reuse another layer's texels, which `content` handles today (`frame.rs:2793-2797`). The byte
  budget accounting moves from per-effect to per-pool.

### Measure in GPU-PEER-BENCH

- Bytes uploaded per frame (`Drawn.uploaded`, `atlas_bytes`) against GPUI's instance bytes (the scene vectors'
  lengths times the record sizes) for hover, scroll and a steady frame.
- Texture and bind-group creations per popover open/close cycle (`bind_groups_made`, `gpu/mod.rs:2109`), and
  CPU time of that frame.
- Resident GPU memory after a docs walk (atlas, layers, reads).

---

## 4. Effects, and frames whose damage is large

### What each peer does

- **Shadows.**
  - GPUI: closed-form blurred rounded box, erf-based (`gpui_platform_apple/src/shaders.metal:479-551`).
  - Impeller: closed form for a rounded rect and a rounded superellipse (`entity/contents/solid_rrect_blur_contents.h:19-21`).
  - Skia: analytic rect, rrect and circle blur masks (`geom/AnalyticBlurMask.h:29-31`, `geom/AnalyticRRectBlurMask.h`).
  - WebRender: renders and blurs a mask, scaled down while sigma exceeds the maximum (`box_shadow.rs:215-229`),
    and caches it (`box_shadow.rs:267`).
- **Opacity groups.**
  - GPUI multiplies opacity into each element (`gpui/src/window.rs:5021-5036`), which is wrong where children
    overlap.
  - Impeller distributes opacity when the content allows (`canvas.cc:1844-1849`) and otherwise saves a layer.
- **Backdrop blur.**
  - GPUI has none in the scene; only the OS window blur (`gpui/src/platform.rs:3142`).
  - Impeller saves a layer with a backdrop filter, and shares one backdrop texture among the filters with the same
    `backdrop_id` (`canvas.cc:1909-1928`). An advanced blend uses framebuffer fetch where the device has it;
    otherwise the pass ends (`canvas.cc:2472-2480`).
  - Skia scales down past `kMaxLinearBlurSigma` (`src/gpu/BlurUtils.h:36`).
- **Content that moves.**
  - WebRender caches tiles in the space of their scroll root (`tile_cache/mod.rs:216-219`) and keeps one tile
    height beyond the screen "to avoid re-drawing tiles if the user is scrolling up and down small amounts"
    (`tile_cache/mod.rs:1670-1677`). A scroll re-composites the tiles and rasterises none.
  - GPUI redraws everything every frame.

### What we do

- **Shadows.** GPUI's closed form, plus a superellipse variant (`gpu/shaders.wgsl:233-245`, `319-324`). No
  offscreen pass.
- **Opacity.** Folded into instances unless the group's primitives overlap (a sweep, `frame.rs:1680-1720`;
  `frame.rs:5-15`), so it is correct where GPUI is wrong, and offscreen only when needed (Impeller's peephole). A
  kept layer of a fading group is composited again, not redrawn (`frame.rs:14-15`).
- **Backdrop blur and blend.**
  - Each read ends the pass, copies, blurs (halved past sigma 4, as Skia does), then begins the pass again
    (`read.rs:1-26`, `read.rs:36-41`, `frame.rs:3651-3690`).
  - Damage that meets a blurred box grows to the whole box (`frame.rs:2109-2115`).
  - No sharing across reads of one backdrop.
- **Content that moves.** A chunk's signature includes its offset (`frame.rs:1848-1873`), and the canvas is one
  surface redrawn inside the damage: "the background, then every entry that meets them" (`frame.rs:17-22`). So:
  - A scroll damages the old and new rect of every chunk under the scroller, so the whole scroller viewport is
    redrawn every scroll frame. This is from the code path; no repro was run. The data chunks and the canvas world
    have their own tiles (`frame.rs` `tile_passes`), but UI lists do not.
  - A full-window overlay whose opacity animates (a dialog's or sheet's `bg-black/50` fade) damages the window
    every frame of the fade. Every page chunk is then drawn again under it, although the page did not change.
    The dialog's own layer is kept (`frame.rs:14-15`), but the page beneath has no surface of its own.

### Where a peer is better, and why

- **Scroll.** WebRender and Chromium cc keep content in textures in the scroller's own space, so a scroll is a
  composite of kept tiles, and only newly exposed tiles rasterise. We rasterise the whole viewport per scroll
  frame. Our per-frame CPU cost is small (retained records, no upload), so the cost is GPU fill and energy at
  120 Hz on lists and charts, exactly the Ambition's workloads.
  - A cheaper step fits our design: since D257/D266 floor the drawn scroll to a device pixel, a scroller whose
    content moved by a whole number of device pixels can shift its region of the canvas (a GPU copy through
    scratch, since WebGPU forbids an overlapping copy within one texture) and redraw only the exposed strip plus
    what lies above the scroller.
- **Fades over a static page.** cc composites the overlay layer over unchanged page tiles. We pay a full page
  redraw per frame of every dialog, sheet or drawer open and close.
- **Shared backdrop.** Impeller's `backdrop_id` shares one blurred backdrop among siblings. Our reads are each a
  pass split plus a blur. This matters only on glass UIs with several blurred panels.

### Adoption risk

- Both "scroll" and "fade over static" need more than one retained surface: the base below the moving or fading
  entry is kept as its own texture and composited.
- That collides with ADR-0016's single-canvas damage model, the published `LayerStage`s that input reads
  (ADR-0016 "The layers a frame was drawn with are published for input"), sticky and fixed content, text with
  subpixel AA over a transparent layer, and the 64 MB layer budget.
- The cold check must compare pixels of the composited result, not only the plan.
- A copy-scroll is narrower, but must get right: content above the scroller that does not move, clip edges, and
  the half-pixel case when the offset is not a whole device pixel (fall back to a full redraw).

### Measure in GPU-PEER-BENCH

- `Drawn.damage` (px), `draws`, `gpu` per frame over three runs:
  - (a) a 10 s fling of a windowed 1M-row list;
  - (b) a 1M-point line chart panned;
  - (c) a dialog open and close (about 24 frames at 120 Hz) over a 1k-row data table.
- GPUI on the same scenes. GPUI pays the whole window every frame, so it bounds what a full redraw costs here.
- GPU power for each.

---

## 5. Comparison at a glance

| Sub-problem | GPUI | WebRender | Skia Graphite | Impeller | Us |
|---|---|---|---|---|---|
| Pipelines per page | one per kind (~9) | many specialised | per paint/step | per entity type | **one uber quad + path + Slug + fill** |
| Reorder | max-intersecting order per frame | back-search to the first overlap | sort key (order, pipeline, binding) | none | adjacency only, at the floor on shadcn pages |
| Opaque culling | depth prepass, memoryless | depth front to back, tile occlusion | depth, inner fill | `kSrc`, clear-colour collapse | clear-colour collapse per damage part only |
| Upload per steady frame | whole scene | per-frame data, cached tiles | per recording | per frame | **0 B** (no submit) |
| Damage | none | per tile | n/a (the client's job) | none | **per rect, scissored** |
| Images | atlas ≤ 512 px | texture cache | atlas/texture | texture | **one texture and bind group each** |
| Offscreen reuse | n/a | render-target pool | scratch | render-target cache by descriptor | per effect only |
| Shadows | closed form | blurred mask, cached | analytic mask | closed form | closed form |
| Opacity group | multiply, wrong on overlap | picture | layer | peephole or layer | **fold, or a layer on overlap** |
| Scroll | redraw all | composite of kept tiles | n/a | redraw | redraw the viewport |
| AA | analytic, 1 sample | analytic, plus masks | analytic, MSAA for some paths | MSAA 4x | analytic, 1 sample |

## 6. Gaps worth closing, ranked

| # | Gap | Expected gain | Cost | Evidence needed before building |
|---|---|---|---|---|
| 1 | **Scroll redraws the whole viewport** (offset in the chunk signature, `frame.rs:1848-1873`; peers: WebRender tiles in scroll-root space `tile_cache/mod.rs:216-219, 1670-1677`). First step: copy-scroll by whole device pixels (D257 floors the drawn scroll) and redraw the exposed strip. Then, if needed, tiles in the scroller's space. | Per scroll frame: GPU fill from the viewport down to one strip, on the Ambition's main workload (long lists, charts). An energy win at 120 Hz | M (copy-scroll); L (tiles) | `damage` px, `gpu` and GPU power during a 1M-row fling against GPUI. Build only if `gpu` per scroll frame is a visible share of the frame budget, or power differs by more than ~20% |
| 2 | **Fades and moves over a static page redraw the page** (`frame.rs:17-22`): a dialog, sheet or drawer open or close redraws every chunk under a full-window overlay each frame. Keep the base as its own surface while only entries above it animate (cc's composited layers) | 0 page redraws during an open or close; lower input-to-photon on heavy pages | L (a second retained surface, plus the LayerStage and cold-check work). Shares its mechanism with #1's tile step | `damage`, `draws` and `gpu` per frame of a dialog open over a 1k-row table or a 1M-point chart. Build if a frame exceeds half the 120 Hz budget, or `gpu` is much more than GPUI's whole-window frame |
| 3 | **Layer textures are not pooled across effects** (`frame.rs:2787-2790`, `gpu/mod.rs:2107-2111`; Impeller `render_target_cache.h:14-18`) | No texture or bind-group creation on the frame a popover, tooltip or dialog opens | S | Texture creations (`bind_groups_made`) and CPU time of the opening frame per open/close cycle. Build if creations are above 0 in steady use |
| 4 | **Opaque culling beyond the root background.** Step a: chunk-level CPU occlusion inside a damage part (WebRender's large occluder, `batch.rs:476-487`; our `opaque_over` generalised). Step b, only if a still shows overdraw: a depth prepass with a transient depth attachment (GPUI `metal_renderer.rs:749, 849-856`; wgpu `TRANSIENT_ATTACHMENT`) | Fewer fragments on full-redraw frames (resize, first frame, #1 and #2 while they stand): stacked cards, dialog body, opaque list rows | S (a); M-L (b: a per-draw depth base, since slot order is not paint order) | A new drawn-area counter (overdraw factor) on a resize and on a data-table page. Build (a) if the factor is above ~2.5. Build (b) only if `gpu` stays above budget after (a) |
| 5 | **One draw per image** (`gpu/chunks.rs:635`; GPUI atlas ≤ 512 px `metal_atlas.rs:25-29`) | N visible images become 1 draw (the `avatar` floor goes 10 -> 1). Mostly CPU encode; small GPU gain | S-M (an atlas slot with a gutter or clamp), or M (a binding array plus a fallback) | `draws` and encode time on a 50-row avatar list. Build if draws dominate the frame's encode time, or once ten or more images a frame is a judged demo |
| 6 | **No shared backdrop read** (Impeller `canvas.cc:1909-1928`) | One pass split and one blur for sibling blurred panels | M | A judged demo with at least 2 blurred siblings. None in shadcn now: park |
| 7 | **Reordering** (GPUI / Skia) | Only on synthetic `mixed` (3.0x) and `apart` (2.0x); every shadcn page is at its floor | M, with the second-order cost against retained chunks | D341 stands. Revisit only if the zoomed-canvas-with-labels scene (Slug interleave) shows more than 2x |
| 8 | **Upload path** (GPUI shared write-combined buffers; wgpu `MAPPABLE_PRIMARY_BUFFERS`) | Probably none: steady frames upload 0 B, a hover 36 B | M | Only if a profile shows the `write_buffer` copy for a whole data-chunk rewrite (1M points, 8 MB) |
| 9 | **Uber-shader occupancy** (one fragment shader branching over 11 kinds, `record.rs:23-33`; GPUI's shaders are split per kind) | Unknown. Possibly lower register pressure on quad-heavy frames | M-L | An Xcode GPU capture comparing occupancy and registers of our primitive fragment entry (appended to `shaders.wgsl`, see `shaders.wgsl:34`) against GPUI's `fs_quad` (`gpui_renderer_wgpu/src/shaders.wgsl:598`). Evidence only, no build |

Not gaps, kept as they are:
- **Analytic AA, one sample.** Same as GPUI, cheaper than Impeller's MSAA.
- **Closed-form shadows.** Same as GPUI and Impeller, cheaper than WebRender's cached blur task.
- **Opacity folding.** Correct where GPUI is wrong.
- **Texture-array atlas.** One bind group for all pages, where GPUI binds one per page.
- **Retained instances.** 0 B on a steady frame, where GPUI uploads the whole scene every frame.

## 7. Bench protocol notes for GPU-PEER-BENCH

- **Two regimes.** GPUI draws the whole window every frame, and we draw only the damage. Report both:
  - (i) the natural frame (hover, scroll, fade): what users get;
  - (ii) a forced full redraw (resize or first frame): what each renderer costs per pixel.

  Comparing only (i) flatters us. Comparing only (ii) hides our damage model.
- **Counters per frame.**
  - Ours: `draws`, `pipeline_sets`, `bind_sets`, `uploaded`, `atlas_bytes`, `damage`, `layers`, `layers_kept`,
    `gpu` (`scene.rs:986-1060`).
  - GPUI: batches from `scene.batches()`, instance bytes, and GPU time from its query set
    (`wgpu_renderer.rs:1436-1440`). GPUI's Metal renderer is its macOS default, so bench GPUI on Metal and note
    that ours goes through wgpu's Metal backend.
  - To add before the bench (measure only): a drawn-area or overdraw counter, and texture creations per frame.
- **Quiet machine.** 1-minute load below the CPU count (AGENTS.md). Same window size and scale factor (2x), and
  120 Hz ProMotion pinned. GPU power from `powermetrics --samplers gpu_power -i 1000`.
