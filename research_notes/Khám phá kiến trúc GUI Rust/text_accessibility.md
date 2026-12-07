# Rust text rendering/editing stacks and accessibility integration (state as of 2026-11-21)

Method: I shallow-cloned linebender/parley (HEAD 0691d4a, 2026-11-20), pop-os/cosmic-text (b07cb90, 2026-10-27), AccessKit/accesskit (432d066, 2026-11-15) and linebender/xilem (22f32c7, 2026-11-20) into `references/`. I read the existing `references/zed`, `references/bevy` (0.20.0-dev, 2026-11-19), `references/blitz`, `references/iced` and `references/freya`, the cargo registry sources (skrifa 0.49, accesskit_winit 0.34.2), plus a few web sources. File:line citations point at those checkouts and are written as GitHub URLs or local paths.

Project baseline: `crates/gui/Cargo.toml` uses `cosmic-text = "0.19"`, `accesskit = "0.25"`, `accesskit_winit = "0.34"` and `wgpu = "30"`.
- `ShapeKey` in `crates/gui/src/text.rs:252-267` includes `width: Option<u32>`. A width change is therefore a cache miss that reshapes the whole paragraph, so shaping and line breaking are not separated in our cache.
- Glyphs are rasterised with `SwashCache::get_image_uncached` (`text.rs:594`).
- The a11y tree is built by `access::tree` over the whole frame (`access.rs:36`). It is sent through `accesskit_winit::Adapter::update_if_active` (`window.rs:445`), so it is built lazily, only while an assistive technology (AT) is active. It is never incremental.
- Node ids are `hash(NodePath)` (`access.rs:21-24`).
- IME: winit `Ime::Preedit/Commit/Disabled` are handled in `window.rs:393-398`, with `set_ime_cursor_area` at `window.rs:467`.

## Q1. Parley vs cosmic-text: architecture, quality, inline boxes, fallback, editing, adoption, maintenance

### Takeaway
By late 2026 Parley is the stronger and much more active foundation:
- It shapes with HarfRust and segments with ICU4X.
- It has CSS-grade line-box, white-space and vertical-align semantics and real `InlineBox` support (U+FFFC).
- It provides the `PlainEditor` (IME compose, ime_cursor_area, word/visual movement) and an accessibility hook.
- It ships a new low-level `parley_engine`.
- It released monthly in 2026 (0.8 to 0.13).

cosmic-text 0.19 (April 2026) is still fine for plain UI labels. However, it has had no release for about 7 months, lacks inline boxes, and pins older harfrust/skrifa. Bevy (main) and Blitz moved to Parley; iced still uses a cosmic-text fork; Zed uses platform text on macOS and cosmic-text in its wgpu path.

### Cited Findings
**Release history and dependencies**
- Parley workspace version 0.13.0. Deps: `fontique 0.13`, `harfrust 0.15`, `icu_segmenter ~2.3`, `icu_properties 2.3`, `skrifa 0.49`, `swash 0.2.10` — [parley/Cargo.toml:27-70](https://github.com/linebender/parley/blob/main/Cargo.toml)
- Parley release cadence: 0.7.0 (2025-11-24), 0.8.0 (2026-03-27), 0.9.0 (2026-04-21), 0.10.0 (2026-06-01), 0.11.0 (2026-06-24), 0.12.0 (2026-10-09), 0.13.0 (2026-11-06). Unreleased main bumps the MSRV to 1.96 — [parley/CHANGELOG.md:15-603](https://github.com/linebender/parley/blob/main/CHANGELOG.md)
- 0.6.0 (2025-10-06): "Parley now uses HarfRust rather than Swash. This means that Parley now has production-quality shaping for all scripts and can be recommended for general usage." — [parley CHANGELOG.md:520-523](https://github.com/linebender/parley/blob/main/CHANGELOG.md)
- 0.7.0 fixed a large-paragraph performance bug: "time to perform layout was non-linear ... paragraphs of text with more than ~1k characters was very slow" — [parley CHANGELOG.md:463-468](https://github.com/linebender/parley/blob/main/CHANGELOG.md)

**0.12.0 (2026-10-09)**
- Introduces `parley_engine`. It "analyzes paragraphs of text, resolving details like line break opportunities, grapheme boundaries, bidirectional text embedding levels, and emoji presentation, and shapes them with caller-provided font selection. Layout decisions ... are left to the caller." Parley itself is built on it, and "work is underway to support reshaping of lines" (e.g. a break inside a ligature) — [CHANGELOG.md:113-121](https://github.com/linebender/parley/blob/main/CHANGELOG.md)
- Adds CSS Text 4 whitespace hanging, `WhiteSpaceCollapse`, CSS 2.2 `vertical-align` for inline boxes and spans, line boxes sized per the CSS line-box model, and the CSS `line-break` property for CJK — [CHANGELOG.md:122-150](https://github.com/linebender/parley/blob/main/CHANGELOG.md)
- `Cluster` now spans extended grapheme clusters, so "Carets and selections no longer land inside graphemes; within a ligature, carets land between its graphemes at evenly spaced positions" — [CHANGELOG.md](https://github.com/linebender/parley/blob/main/CHANGELOG.md)
- Adds `Layout::text_len`, `Cursor::upstream_cluster/downstream_cluster`, `PlainEditor::is_cursor_visible` and `PlainEditorDriver::set_selection`, "Together these make it possible to build an accessibility integration outside of Parley" (#716 by DataTriny, the AccessKit maintainer) — [CHANGELOG.md](https://github.com/linebender/parley/blob/main/CHANGELOG.md)
- Adds `set_base_direction` on the builders and `PlainEditor` — [CHANGELOG.md](https://github.com/linebender/parley/blob/main/CHANGELOG.md)

**0.13.0 (2026-11-06)**
- In-flow inline boxes are represented as U+FFFC, and each box becomes its own `Cluster` — [CHANGELOG.md:19-60](https://github.com/linebender/parley/blob/main/CHANGELOG.md)
- `Layout::primary_caret` handles carets at bidi direction changes — [CHANGELOG.md](https://github.com/linebender/parley/blob/main/CHANGELOG.md)
- `Shaper::shape_text(.., produce_safe_to_concat_flags)` exposes `is_safe_to_concat_before`, i.e. where text may change without reshaping neighbours. This is a building block for incremental reshaping — [CHANGELOG.md](https://github.com/linebender/parley/blob/main/CHANGELOG.md)
- Breaking change: alignment must be set before `break_all_lines` (`Layout::set_alignment`) — [CHANGELOG.md](https://github.com/linebender/parley/blob/main/CHANGELOG.md)

**Inline boxes and editing APIs**
- `InlineBox { id: u64, index (byte offset of a U+FFFC), ... }`. The id is opaque and copied to `PositionedInlineBox::id` — [parley/src/inline_box.rs:15-30](https://github.com/linebender/parley/blob/main/parley/src/inline_box.rs)
- `PlainEditor` API: `insert_or_replace_selection` (editor.rs:165), `set_compose(text, cursor)` (:350), `set_compose_byte_range` (:389), `clear_compose` (:400), `move_word_left` (:523) and `ime_cursor_area() -> BoundingBox` (:842) — [parley/src/editing/editor.rs](https://github.com/linebender/parley/blob/main/parley/src/editing/editor.rs)

**Fontique (font enumeration and fallback)**
- Platform backends: `coretext.rs`, `dwrite.rs`, `fontconfig.rs`, `android.rs`.
- Modules: `fallback.rs`, `script.rs`, `matching.rs`, `generic.rs`, `source_cache.rs`. This gives system enumeration plus per-script/locale fallback through the platform's own fallback data — [parley/fontique/src](https://github.com/linebender/parley/tree/main/fontique/src)
- Fontique is not one of our dependencies today. cosmic-text instead uses `fontdb 0.24` with an optional `fontconfig` feature — [cosmic-text/Cargo.toml:16-47](https://github.com/pop-os/cosmic-text/blob/main/Cargo.toml)

**cosmic-text**
- 0.19.0 was released 2026-04-22. Deps: `harfrust 0.12` (vs 0.15 in Parley), `skrifa >=0.40,<=0.44` (vs 0.49), `swash 0.2.10`, `unicode-bidi 0.3.18` — [cosmic-text/Cargo.toml](https://github.com/pop-os/cosmic-text/blob/main/Cargo.toml)
- Last commit as of the clone: 2026-10-27 — [pop-os/cosmic-text](https://github.com/pop-os/cosmic-text)
- 0.19 changes:
  - Buffer setters are lazy (#483).
  - `shape_until_scroll` was optimised for large line counts (#490), and a modified buffer line is handled (#494).
  - Variable font matching uses the wght axis (#486).
  - Adds text decoration (#480) and `BufferLine::layout_runs` (#484).
  - Source: [cosmic-text CHANGELOG.md:8-33](https://github.com/pop-os/cosmic-text/blob/main/CHANGELOG.md)
- cosmic-text architecture: `Buffer` holds `BufferLine`s (one per hard line). Each line caches `shape_opt` and `layout_opt` separately (`Cached<Vec<LayoutLine>>`, buffer_line.rs:14-290), so a width change re-wraps without reshaping. There is also a `shape_run_cache.rs`, and editors live in `src/edit/{editor.rs, vi.rs, syntect.rs}` — [cosmic-text/src](https://github.com/pop-os/cosmic-text/tree/main/src)

**Who uses which**
- Bevy main (0.20.0-dev): `parley = "0.11"`, `swash = "0.2.6"`, `accesskit = "0.25"`, `accesskit_winit = "0.34"` — `references/bevy` Cargo.toml files (local checkout, 2026-11-19)
- Blitz: `parley = "0.13"`, `skrifa 0.49`, accesskit 0.25 plus per-platform adapters — `references/blitz` Cargo.toml files
- iced: `cosmic-text = { git = "https://github.com/hecrj/cosmic-text.git", rev = "6adc236..." }` (a fork) — `references/iced/Cargo.toml`
- Zed/GPUI: platform text system on Apple (`crates/gpui_apple/src/text_system.rs`, CoreText) and `cosmic-text = "0.19.0"` in its wgpu backend (`crates/gpui_wgpu/src/cosmic_text_system.rs`) — `references/zed`
- Masonry (Xilem) widgets use parley/PlainEditor: `masonry/src/widgets/{text_area.rs, label.rs, variable_label.rs, badge.rs, virtual_scroll.rs}` — [linebender/xilem](https://github.com/linebender/xilem)
- makepad vendors `rustybuzz 0.18` (its own fork in `libs/rustybuzz`) — `references/makepad`

### Inferences
**Recommendation: migrate to Parley + fontique.** This fixes the missing inline boxes (icons/chips in text), grapheme-correct carets, bidi carets and CSS-like line boxes. It also lets us delete parts of `edit.rs` in favour of `PlainEditor`, or reuse its cursor/selection logic while keeping our own editing commands. Shadcn components (Badge in text, inline Kbd, mentions) need inline boxes, which cosmic-text cannot do.

**Split our cache to match Parley's two phases.**
1. Build/shape, keyed by (content, styles, font size, scale).
2. `break_all_lines(width)` plus `set_alignment`, which is cheap and re-run when the width changes.

Today `ShapeKey.width` forces a full reshape on every width change, for example during window resize or while a flex container measures text at min and max widths. Note that even with cosmic-text we could keep one `Buffer` per content key and call `set_size` to re-wrap without reshaping.

**Risks.** Parley's API breaks on every minor release (0.12 and 0.13 were both heavily breaking), the MSRV rises to 1.96 on main, and ICU data size grows. Our "no backward compatibility" stage tolerates this. Pin and upgrade deliberately.

**Glyph rasterisation stays ours.** Parley only lays out. We keep rasterising through swash or skrifa ourselves; Parley's `examples/swash_render` shows the integration. Our wgpu atlas design (CacheKey-like key = font id + glyph id + size + subpixel bin + variation coordinates) carries over.

### Gaps
- I ran no benchmarks of Parley vs cosmic-text. `parley_bench` exists in the repo, but I found no published cross-library numbers.
- I did not confirm whether Bevy's 0.20 release pins Parley 0.13; main still says 0.11.
- I did not verify COSMIC desktop's current pinned cosmic-text revision.

## Q2. Glyph rasterisation quality: hinting, subpixel, LCD, gamma/contrast, colour emoji, atlas strategies

### Takeaway
For a UI framework on modern (mostly HiDPI) displays, the recommended path is grayscale AA in an R8 atlas with subpixel-x bins (we already do this), plus three additions:
- A DirectWrite-style contrast and gamma "alpha correction" in the text fragment shader. Zed's WGSL is a ready reference, ported from Windows Terminal.
- Optional skrifa autohinting at 1x scale.
- RGBA colour-glyph handling for COLR/sbix/CBDT.

LCD subpixel AA is not worth it on macOS, where it has been off by default since Mojave. On Windows it matters only for low-DPI users and complicates transparency.

Slug-style GPU curve rendering became patent-free in March 2026 and HarfBuzz has an `hb-gpu` implementation. It is a credible future option for zoom/animation-heavy text, but is not needed for UI text at fixed sizes.

### Cited Findings
**Zed's text gamma and contrast**
- GPUI's wgpu shader carries "Contrast and gamma correction adapted from microsoft/terminal ... dwrite.hlsl" — [zed crates/gpui_wgpu/src/shaders.wgsl:31](https://github.com/zed-industries/zed/blob/main/crates/gpui_wgpu/src/shaders.wgsl)
- The functions, from the same file:
  - `color_brightness` uses Rec.601 weights (0.30, 0.59, 0.11).
  - `light_on_dark_contrast(k, color) = k * saturate(4*(0.75 - brightness))`.
  - `enhance_contrast(a, k) = a*(k+1)/(a*k+1)`.
  - `apply_alpha_correction(a, b, g) = a + a*(1-a)*((g.x*b + g.y)*a + (g.z*b + g.w))`.
  - All are applied to the sampled R8 coverage before blending (shaders.wgsl:33-77, used at :1402) — [zed shaders.wgsl](https://github.com/zed-industries/zed/blob/main/crates/gpui_wgpu/src/shaders.wgsl)
- `get_gamma_correction_ratios(gamma)` is a 13-entry table for gamma 1.0–2.2, taken from DirectWrite's "gamma-incorrect target ratios". The uniforms are `gamma_ratios`, `grayscale_enhanced_contrast` and `subpixel_enhanced_contrast` — [zed crates/gpui/src/platform.rs:1763-1790](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/platform.rs); [gpui_wgpu/src/wgpu_renderer.rs:103-105,1347](https://github.com/zed-industries/zed/blob/main/crates/gpui_wgpu/src/wgpu_renderer.rs)
- GPUI also ships a separate `shaders_subpixel.wgsl` (LCD path) — [zed crates/gpui_wgpu/src](https://github.com/zed-industries/zed/tree/main/crates/gpui_wgpu/src)

**Gamma and linear blending**
- Linebender wiki on gamma, author unnamed:
  - Text blended with "linear-correct gamma" looks "weak and spindly" compared with sRGB-space blending.
  - Choosing a gamma is "fundamentally a question of aesthetics" for thin dark strokes on light backgrounds.
  - Apple has long used "fairly heavy stem darkening".
  - Linear blending should be the basis of rendering, but thin strokes need explicit attention.
  - Source: [Linebender graphics wiki: Gamma](https://linebender.gitbook.io/linebender-graphics-wiki/gamma)
- FreeType: text needs linear alpha blending plus gamma correction and/or stem darkening for good results — [FreeType text-rendering-general](https://freetype.org/freetype2/docs/hinting/text-rendering-general.html)
- Skia's design note on the "raster tragedy" (contrast/gamma hacks for text) — [Skia: The Raster Tragedy in Skia](https://docs.skia.org/docs/dev/design/raster_tragedy/). I did not fetch it, so I have no detailed claims from it.
- GTK's 2024 analysis of fractional scales, hinting and subpixel positioning — [GTK blog 2024-03-07](https://blog.gtk.org/2024/03/07/on-fractional-scales-fonts-and-hinting/). Not fetched.

**LCD subpixel AA on macOS**
- macOS 10.14 Mojave disabled subpixel (LCD) antialiasing by default. WebKit's commit notes the change and that it let WebKit drop a memory-heavy text layer format — [WebKit r239306](https://trac.webkit.org/r239306); [mjtsai](https://mjtsai.com/blog/2018/07/13/macos-10-14-mojave-removes-subpixel-anti-aliasing/)
- Sources disagree on whether the code was removed or only disabled by default — [mjtsai](https://mjtsai.com/blog/2018/07/13/macos-10-14-mojave-removes-subpixel-anti-aliasing/)

**Hinting and colour glyphs (skrifa)**
- skrifa 0.49 `outline::hint::Engine` offers `Interpreter` (TrueType/PostScript), `Auto(Option<GlyphStyles>)` (the autohinter, "just-in-time adjustment of outlines") and an `AutoFallback` mode following FreeType's rules — `~/.cargo/registry/.../skrifa-0.49.0/src/outline/hint.rs:39-50`; [googlefonts/fontations](https://github.com/googlefonts/fontations)
- skrifa exposes colour outlines (`src/color/mod.rs`, COLR) and bitmap strikes, "prefer[ring] sbix, CBDT, and CBLC formats in that order" — skrifa-0.49.0 `src/bitmap.rs:8-24`
- Parley's workspace has a `parley_emoji` crate (not inspected in detail) — [parley repo](https://github.com/linebender/parley)

**Slug**
- Eric Lengyel dedicated the Slug patent (granted 2019, would have run to 2038) to the public domain on 2026-03-17. The Slug software product itself remains commercial — [Terathon: A Decade of Slug](https://terathon.com/blog/decade-slug.html) (via [Hackaday 2026-03-20](https://hackaday.com/2026/03/20/slug-algorithm-for-on-gpu-rendering-of-fonts-with-bezier-curves-now-in-public-domain))
- HarfBuzz added an `hb-gpu` module implementing Slug, and "Sluggish" is an Unlicense reference implementation — [Hackaday](https://hackaday.com/2026/03/20/slug-algorithm-for-on-gpu-rendering-of-fonts-with-bezier-curves-now-in-public-domain); [mightycow/Sluggish](https://github.com/mightycow/Sluggish). This is a secondary source, and I did not verify hb-gpu in the HarfBuzz repo.

### Inferences
**Cheapest quality gain: port Zed's `apply_contrast_and_gamma_correction` into our glyph fragment shader.** It is about 40 lines of WGSL plus a 13-row table; keep the provenance and MIT credit from Windows Terminal. Defaults reported elsewhere are gamma ~1.8 and grayscale enhanced contrast ~1.0, but I did not verify the exact values in the Zed source; check `platform.rs` before porting. It fixes the "thin, washed-out text" look that comes from blending R8 coverage naively in sRGB or linear space.
- Pitfall: we render to an sRGB surface. If our blend happens in linear space (an `*Srgb` swapchain format), text will look thinner still, so decide the blend space explicitly. Many UI toolkits blend text in sRGB (gamma-space) on purpose.

**Hinting.** Use skrifa's autohinter only at device scale 1.0 (and maybe 1.25). At 2x and above, unhinted text with subpixel positioning is standard. Hinting also breaks the assumption that advance width scales linearly. Use vertical-only "light" hinting to keep layout widths stable.

**Atlas.**
- Keep per-size bitmap atlases: R8 for coverage and RGBA8 for colour glyphs, which swash/skrifa render as COLRv0/v1 painted to RGBA, sbix PNG, or CBDT PNG.
- Add LRU eviction by frame generation.
- Use 4 horizontal subpixel bins and 1 vertical bin, which is what cosmic-text's CacheKey uses.
- SDF/MSDF suits game/zoom UI but blurs small UI text and loses hinting.
- Slug/vello-style curve rendering is resolution-independent. It now has no patent risk, but costs more per fragment and needs careful AA for small sizes. Consider it for zoomed canvases and animations, not as the default.

**LCD.** Skip it, or make it Windows-only and opt-in. It needs an opaque known background (or dual-source blending), plus per-channel gamma; GPUI keeps a separate shader for this.

### Gaps
- I found no primary-source measurements comparing text quality or performance between Slug/vello GPU text and atlas text for UI sizes.
- I did not read Raph Levien's own posts; the search did not surface them.
- I found no Windows 11 data on how many users still run ClearType at 100% DPI.

## Q3. Text editing at scale: ropes, incremental shaping/layout, virtualisation

### Takeaway
Large-document editors converge on three ideas:
- A B-tree rope with summaries (Zed's SumTree).
- Per-line, not per-document, shaping and layout caches keyed by line content, with a two-generation (previous/current frame) cache to evict unused lines.
- Laying out only visible rows.

cosmic-text already does per-line caching (`BufferLine` shape/layout caches, `shape_until_scroll`). Parley is paragraph-oriented, so a code editor on Parley would use one Layout per line or paragraph.

### Cited Findings
**Zed**
- Zed's "rope isn't really a rope": it is backed by a SumTree, "a thread-safe, snapshot-friendly, copy-on-write B+ tree" whose internal nodes hold summaries. These summaries enable fast offset to line/column conversion — [Zed Decoded: Rope & SumTree (2024-04)](https://zed.dev/blog/zed-decoded-rope-sumtree); [Rope Optimizations Part 1 (2024-11)](https://zed.dev/blog/zed-decoded-rope-optimizations-part-1)
- GPUI `LineLayoutCache` keeps `previous_frame` and `current_frame` `FrameCache`s. Each holds `lines: FxHashMap<Arc<CacheKey>, Arc<LineLayout>>` and `wrapped_lines`, plus `used_lines` lists. A `font_generation` counter invalidates both caches when fonts change — [zed crates/gpui/src/text_system/line_layout.rs:477-510](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/text_system/line_layout.rs)
- Shaped lines are reused from the previous frame if requested again; otherwise they are dropped. Our `FrameCache` in `crates/gui/src/cache.rs` is the same idea.

**cosmic-text**
- `BufferLine` caches shaping (`shape_opt`) and wrapping (`layout_opt`) separately; edits invalidate one line only — [cosmic-text src/buffer_line.rs:14-290](https://github.com/pop-os/cosmic-text/blob/main/src/buffer_line.rs)
- 0.19 optimised `shape_until_scroll` for large line counts (#490) — [CHANGELOG](https://github.com/pop-os/cosmic-text/blob/main/CHANGELOG.md)

**Parley**
- 0.13 added safe-to-concat flags: "whether the text can be changed on one side of the shaped cluster's start". `parley_engine` says "work is underway to support reshaping of lines" — [parley CHANGELOG](https://github.com/linebender/parley/blob/main/CHANGELOG.md)
- Masonry has a `virtual_scroll.rs` widget that uses parley — [xilem masonry/src/widgets/virtual_scroll.rs](https://github.com/linebender/xilem/blob/main/masonry/src/widgets/virtual_scroll.rs)

### Inferences
**For shadcn-rs (form inputs, textareas, chat-sized documents):**
- Keep a `String` per input.
- Cache by content hash per paragraph, splitting at hard line breaks, so a keystroke in a 10k-line textarea reshapes one paragraph.
- Re-wrap on width changes without reshaping.
- Virtualise rows outside the viewport.

**Code-editor-scale text.** If we ever need it, adopt a rope (`ropey`, or a SumTree-like crate). Lay out only visible lines, keyed by (line content, style runs), with two-generation eviction exactly like GPUI.

**Incremental reshaping within a paragraph.** Harfrust's "unsafe to break/concat" flags (now exposed by Parley) let you reshape only the edited cluster span. Nobody in the Rust ecosystem ships this generally yet, so treat it as future work.

### Gaps
- I did not research Lapce/floem or the Xi-editor retrospectives in this pass, for lack of time/tool budget.
- I have no first-hand data on Parley layout cost for a single paragraph of more than 100k chars after the 0.7 fix.

## Q4. Accessibility: AccessKit incremental updates, identity, performance, text ranges, framework integrations

### Takeaway
AccessKit's `TreeUpdate` is explicitly designed for incremental updates:
- Send only new or changed nodes.
- A changed parent must be re-sent with its full children list.
- Removed subtrees disappear when they are dropped from the parent's children.
- Every node sent must be complete, because a node replaces the old one wholesale.

Masonry derives updates from per-widget dirty flags (`needs_accessibility` / `request_accessibility`) during a dedicated accessibility pass. Our approach of rebuilding the whole tree every frame (lazily, only when an AT is active via `update_if_active`) is correct but O(tree) per frame. The fix is to diff against the previous frame's nodes and send only those that differ.

For text, AccessKit needs `Role::TextRun` children with `character_lengths`, `word_starts` and (optionally) `character_positions` for screen readers and magnifiers to work on text ranges. Parley's 0.12 APIs and Masonry's `editor.try_accessibility` show how to produce these.

### Cited Findings
**TreeUpdate semantics** (accesskit 0.25.2 — [accesskit/src/lib.rs:3196-3255](https://github.com/AccessKit/accesskit/blob/main/accesskit/src/lib.rs); [docs.rs TreeUpdate](https://docs.rs/accesskit/latest/accesskit/struct.TreeUpdate.html))
- "for performance, an update should only include nodes that are new or changed. AccessKit platform adapters will avoid raising extraneous events for nodes that have not changed ..., but there is still a cost in processing these nodes and replacing the previous instances."
- "Each node in this list will overwrite any existing node with the same ID ... fields that are unchanged ... must still be set." For a non-root node, the parent must be either unchanged and already in the tree, or in the same list.
- To add a child, include the child and the updated parent.
- To remove a child, include the updated parent without it. "Neither the child nor any of its descendants may be included."
- `tree: Option<TreeInfo>` may be omitted if unchanged.
- `tree_id` supports subtrees grafted via `Node::tree_id`. This is new: the first update for a subtree must include `tree`.
- Focus must be supplied in every update.
- "The sender and receiver must be in sync ... Trying to apply it to the wrong tree should immediately panic."

**Versions:** accesskit 0.25.2, accesskit_consumer 0.39.2, accesskit_winit 0.34.2. Adapters: android, ios, macos, unix (AT-SPI, with `atspi-common`), windows, winit — [AccessKit repo](https://github.com/AccessKit/accesskit)

**Text model** ([accesskit/src/lib.rs](https://github.com/AccessKit/accesskit/blob/main/accesskit/src/lib.rs))
- `TextPosition { node, character_index }`: "The node's role must be `Role::TextRun`" (lines 771-784). There is also a `TextSelection { anchor, focus }`.
- `character_lengths` (:2357): line breaks count as one character, and when the caret is at the end of a line "the focus of the text selection should be on the line break".
- `word_starts` (:2359-2387): "AccessKit does not determine word boundaries itself", so they must match the editor's behaviour.
- `character_positions` (:2392-2403) is optional. Without it "AccessKit can't support ... screen magnifiers that track the caret position or screen readers that display a highlight cursor."

**Masonry**
- The accessibility pass skips a subtree if `!state.needs_accessibility`. It rebuilds a node only if `state.request_accessibility && !state.is_stashed`, pushes `(id, node)` into `tree_update.nodes`, then clears both flags (accessibility.rs:32-69).
- `run_accessibility_pass(root, scale_factor) -> TreeUpdate` (:150).
- Node ids come from stable `WidgetId`s.
- Source: [xilem masonry_core/src/passes/accessibility.rs](https://github.com/linebender/xilem/blob/main/masonry_core/src/passes/accessibility.rs)
- `TextArea::accessibility` calls `self.editor.try_accessibility(ctx.tree_update(), node, AccessCtx::next_node_id, origin_x, origin_y, |node, style| set_accesskit_brush_properties(...))`. The parley editor emits TextRun child nodes into the same update and allocates ids through a callback — [xilem masonry/src/widgets/text_area.rs:1064-1090](https://github.com/linebender/xilem/blob/main/masonry/src/widgets/text_area.rs)

**Other implementations**
- Servo's layout builds an AccessKit tree and, after the first update, sends only changed nodes and prunes removed ones — [Servo book: accessibility tree](https://book.servo.org/design-documentation/accessibility/tree.html) (search snippet, not fetched)
- GTK 4.20 has an AccessKit backend (`gtk/a11y/gtkaccesskitroot.c`) — [Debian sources gtk4 4.20.3](https://sources.debian.org/src/gtk4/4.20.3%2Bds-2/gtk/a11y/gtkaccesskitroot.c)
- Bevy, Blitz and Freya all depend on accesskit 0.25 / accesskit_winit 0.34 — local `references/*` Cargo.toml

### Inferences
**Turn the current implementation into a retained diff.**
1. Keep `prev: HashMap<NodeId, Node>` (accesskit `Node` implements `PartialEq`).
2. Each frame, build nodes as now and emit only those not equal to `prev`.
3. Always re-send a parent whose children list changed. AccessKit requires this, and the equality check covers it naturally because `children` is a field.
4. Emit `tree` only on the first update or after a title change.

This keeps O(n) node construction but removes O(n) platform-side replacement and event churn. Once the render becomes component-granular (AGENTS.md "Rendering: direction"), we can go further: mark a11y-dirty at component granularity like Masonry and skip unchanged subtrees entirely.

**Identity.** Our `hash(NodePath)` ids are stable across frames as long as paths and keys are stable, which is what AccessKit needs. Two rules matter:
- Collisions must be impossible or detected; a debug assert in the tree builder would do.
- Text-run child ids must be derived deterministically, e.g. hash(parent, line index), so that unchanged runs are not re-sent.

**Lazy activation must stay.** `update_if_active` already avoids any cost when no AT is running. With diffing, the first activation sends the full tree and later frames send deltas, so `prev` must be reset whenever the adapter (re)activates.

**Text fields need TextRun children.** Required fields: value, `character_lengths` in UTF-8 → char units, `word_starts` matching our word movement, `character_positions`/`widths` from layout clusters, and `text_selection` using TextPositions. Without them VoiceOver cannot read the text by character or word, or follow the caret.
- If we adopt Parley, the `PlainEditor` accessibility helper (as used by Masonry) produces these directly.
- With cosmic-text we would hand-build them from `LayoutRun` glyph clusters.
- `ActionRequest` handling must also support `SetTextSelection` (Masonry uses `PlainEditorDriver::set_selection`).

### Gaps
- I did not inspect egui's AccessKit integration. Per general knowledge it rebuilds per frame with Id-hash node ids, but this is not verified here.
- I did not measure AccessKit's cost for trees of 10k+ nodes. I found no published benchmark.
- I did not research AT-SPI/UIA-specific quirks, such as the UIA TextPattern performance with very long text.

## Q5. IME across platforms with winit

### Takeaway
The standard winit flow is the one we already use, and it matches Masonry:
- `set_ime_allowed(true)` on focus.
- `Ime::Preedit(text, cursor)` replaces the marked/composition range, and `Ime::Commit` inserts.
- `set_ime_cursor_area` positions the candidate window.
- Parley's `PlainEditor` models this with `set_compose(text, cursor)`, `clear_compose()` and `ime_cursor_area()`.

### Cited Findings
- Masonry converts `WinitIme::Preedit(text, cursor) => Ime::Preedit(text, cursor)` and calls `handle.set_ime_cursor_area(position, size)` after layout — [xilem masonry_winit/src/convert_winit_event.rs:25; event_loop_runner.rs:1087](https://github.com/linebender/xilem/tree/main/masonry_winit/src)
- Parley's `PlainEditor::set_compose(&str, Option<(usize, usize)>)`, `set_compose_byte_range`, `clear_compose` and `ime_cursor_area() -> BoundingBox` — [parley/src/editing/editor.rs:350-842](https://github.com/linebender/parley/blob/main/parley/src/editing/editor.rs)
- Our window loop: `WindowEvent::Ime(Preedit|Commit|Disabled)` at `window.rs:393-398`, `set_ime_allowed` at :461-465, `set_ime_cursor_area` at :467 (local).
- The local registry has winit 0.30.13 (local cargo registry).

### Inferences
- Update `set_ime_cursor_area` every frame the caret moves, not only on focus; Masonry calls it from the event loop after layout. macOS positions the candidate window from it on each marked-text change.
- Use the area of the composition range (or caret) given by the editor, as Parley's `ime_cursor_area` does.

### Gaps
- I did not verify macOS marked-text quirks, such as winit emitting an empty `Preedit` before `Commit` or dead-key handling. Check this against winit's macOS backend source, which I did not inspect in this pass.
- I did not check what winit 0.31 changes about IME (`ImeRequest`/surrounding text), or its release status as of late 2026.
