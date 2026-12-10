# Research 2026-12-10: GPUI layout cache with keyed measure, and grapheme-safe truncation

Status: research note (no code changed). Lanes: A is engine lane (layout, text leaf), B is engine lane (text).
Goal: decide what of GPUI's 2026-11/12 layout-cache and truncation work we adopt, adapt or reject.

## (a) What GPUI does

### A. Layout nodes kept across frames, keyed measure

GPUI at `references/gpui` (commit 4ad1a22, 2026-12-10). Before (`references/zed/crates/gpui/src/taffy.rs`,
2026-11-20) the Taffy tree was rebuilt every frame: `clear()` called `taffy.clear()`
(`references/zed/crates/gpui/src/taffy.rs:55-60`), `request_layout` made a fresh `new_leaf`/`new_with_children`
(`:62-83`), `request_measured_layout` boxed a new closure every frame (`:85-113`). Taffy's per-node cache was
therefore always cold.

Now:
- `LayoutScope` (`references/gpui/crates/gpui/src/taffy.rs:151-159`): nodes requested under one element-ID path
  hash, in request order. ID-less elements are matched by ordinal within the nearest ancestor with an ID. A wrong
  match only costs cache hits; style, children and measure are always brought up to date (doc comment `:151-154`).
- `CachedNode` (`:161-169`): the `LayoutStyle` it was converted from, the last frame requested, a `stretched` flag.
- `LayoutCache` (`:171-181`): scopes, nodes, a `free_nodes` list (unrequested last frame, detached, reused before
  allocating, removed at the end of the next frame), the frame counter and the scale factor.
- `acquire_node` (`:304-370`): reuse the ordinal node; compare `LayoutStyle::matches` before converting
  (`:325-332`), compare child ids before `set_children` (`:333-335`); otherwise pop a free node or allocate.
- `LayoutStyle` (`:766-824`): a macro copies only layout-affecting fields plus `rem_size` and `scale_factor`;
  "Conversion reads the copied fields, not `Style`, so a field can't affect layout without also being compared"
  (`:766-767`). This is a by-construction guard against a forgotten key field.
- `evict_unrequested` (`:676-709`): drain free list, push unrequested tails of each scope into free list, drop
  their measure closures now ("Measure functions can hold on to anything"), detach children; debug-assert no free
  node has a parent.
- `compute_layout` (`:453-555`): detach a root from a stale parent (`:470-481`); measure callback passes
  `final_layout = run_mode == PerformLayout` (`:544`); measured size snapped up to device pixels (`:740-742`).
- `clear_if_scale_factor_changed` (`:218-228`) and `clear_layout_cache` (`:206-213`): Taffy styles and measured
  leaf sizes are stored in device pixels, so the whole cache is dropped on a scale change. Called at draw
  (`references/gpui/crates/gpui/src/window.rs:4224-4228`), in `bounds_changed` (`window.rs:3455-3462`) and in the
  test `set_scale_factor` (`window.rs:3822-3831`).
- Keyed measure: `Measure` trait object with a `final_layout` flag (`taffy.rs:28-38`); `KeyedMeasure<K, F>` holds
  key and closure in one `Box` (`:95-132`); `replace_measure_in_place` downcasts the previous context and, when
  the type matches, replaces key and closure in place and asks `reuse(&mut new, &mut old)` (`:40-75`);
  `request_keyed_measure` marks the node dirty only when not reused (`:258-302`). Contexts live in a
  `SecondaryMap` outside Taffy because Taffy's context map hashes every access and marks dirty on replace
  (`:136-138`).
- Public API (`window.rs:6143-6231`): `request_measured_layout` = key `()`, reuse always false (measured every
  frame); `request_keyed_measured_layout(style, key: PartialEq, measure)` = reuse when `key == previous`; doc warns
  "Do not pass a constant key such as `()` unless the measure function's result truly never changes"
  (`window.rs:6162-6169`). Crate-private `request_keyed_measure` exposes `reuse` and `final_layout`.
- Text use (`references/gpui/crates/gpui/src/elements/text.rs:600-858`): `TextMeasure` key = text, runs,
  text_style, font_size, line_height, scale_factor, font_generation, plus the shared `TextLayout` cell.
  `reuse_measurement` (`:617-646`) compares the fields and moves the previous shaped lines into the new cell
  (clones only if someone else holds the `Rc`). `measure` (`:655-801`) short-circuits on same wrap/truncate width
  (`:702-708`) and stores lines only on the final layout or first measure (`:774-785`), because Taffy may serve the
  final size from cache and a probe's lines would be painted in bounds not computed from them (`:651-654`).
- Tests (`taffy.rs:1163-1617`): every test runs two windows, one cached and one that calls
  `clear_layout_cache()` before each frame, and asserts equal bounds (`assert_frames_match_uncached_with`,
  `:1169-1218`) - the same idea as our cold check. Bug-named tests: stretched root style restored on reuse
  (`:1306`), root detached from an unrequested parent (`:1324`), hidden element laid out again when shown
  (`:1351`), measured again only when key changes (`:1377`), rem size (`:1415`), element ids reused by different
  elements (`:1437`), text measured again only when it changes (`:1483`), scale factor (`:1535`), fonts added
  (`:1553`), evicted nodes do not accumulate under id churn (`:1594`).

### B. Grapheme-safe truncation

- `truncation_range` (`references/gpui/crates/gpui/src/text_system/line_wrapper.rs:236-328`) returns the byte
  range to replace with the affix; both endpoints are grapheme boundaries (`grapheme_indices(true)`), for Start,
  End and Middle (2/3 front, 1/3 back budget, `:291-326`). Widths are summed per char from a char-width cache
  (`width_for_grapheme`, `:531-536`) - no shaping, no kerning.
- `truncate_line` (`:331-352`) builds `prefix + affix + suffix` and calls `truncate_runs`.
- `truncate_wrapped_line` (`:354-512`): multi-line clamp; walks graphemes with ICU line-break opportunities
  (`break_indices`, `:515-518`), replicates `wrap_line`'s boundary logic for lines before the last, and on the last
  line tracks the furthest point where the affix still fits; handles `\n`/`\r\n` on the last line and a preferred
  break carrying measured graphemes onto the last line (`:472-487`). Start falls back to a flat
  `width * max_lines` budget, Middle to one line (`:372-383`).
- `trim_truncation_end` (`:539-550`): drops trailing whitespace/ASCII punctuation graphemes before the affix.
- `truncate_runs` (`:577-614`): the affix takes the style of the run on the removed side of the cut ("including
  when the cut falls exactly between differently styled runs"); run lengths sum to the result length.
- Text element guard (`elements/text.rs:725-748`): if the honestly shaped text fits, skip truncation, because the
  char-sum overestimates width and would truncate text that fits exactly.
- Tests: `test_truncation_preserves_graphemes` (`line_wrapper.rs:1071-1164`: combining mark, kana voicing,
  skin-tone emoji, flag, ZWJ sequence, prepended concatenation mark; runs split inside a cluster must not create a
  cut), `test_multiline_truncation_preserves_graphemes` (`:1166-1200`), `test_truncate_runs_preserves_affix_style`
  (`:1424-1508`).
- Before (`references/zed/crates/gpui/src/text_system/line_wrapper.rs:237-410`): `char_indices`, so a cut could
  split a grapheme cluster; Start used `ceil_char_boundary(truncate_ix + 1)`; End used
  `trim_end_matches` on chars; runs were patched by two separate helpers.

## (b) Why: PRs and issues

- zed#67222 "gpui: Keep layout nodes between frames" (merged 2026-11-23,
  https://github.com/zed-industries/zed/pull/67222). Why: GPUI rebuilt Taffy's tree each frame and never benefited
  from Taffy's cache. Instructions/frame: full refresh -2..-20%; ID churn -1..-4%; uniform_list scroll -5.7%.
  Review (anantdgoel): "if an invalidation ever gets missed, it'd show up as layout that's wrong and depends on what
  earlier frames drew, which seems hard to track down" - asked for a runtime switch to call `clear_layout_cache`
  every frame; author declined to keep two modes. Testing: randomized tree, cached vs rebuilt, equal scene and
  hitboxes.
- zed#67223 "gpui: Keep measured layouts while their inputs are unchanged" (merged 2026-11-24,
  https://github.com/zed-industries/zed/pull/67223). Why: a measure closure is new every frame, so no way to
  know it measures the same; every text element stayed dirty and dirtied its ancestors. Adds the keyed API,
  in-place context update, text keying, `max_lines` in the line-layout cache key, cache clear on scale change,
  keyed `list`/`uniform_list` Infer measurements. Results vs main: warm text 32 panels -38.6%, scrolling text rows
  -57.2%, uniform_list scroll -27.5%, inspector 500 rows -52.4%. Verified with 128 seeds / 6,144 frames of the
  randomized cached-vs-rebuild referee. Reviewer concern: the randomized test only compares the new code with and
  without cache, so a change in how text sizes (vs main) would not be caught - a referee that shares the measure
  code cannot see a change in the measure itself.
- zed#67224 "editor: Measure auto-height editors only when their rows change" (merged 2026-12-01,
  https://github.com/zed-industries/zed/pull/67224): key = editor, min/max lines, font, size, line height, soft
  wrap, gutter, and a block-map version that changes whenever buffer-row to display-row mapping changes. Shows the
  cost of explicit keys: an app author must enumerate every input, including a hand-maintained version counter.
- Stale-key bug: zed-industries/gpui#216 (https://github.com/zed-industries/gpui/issues/216) and zed#67284: the
  wrapped line layout cache key lacked `line_clamp`, so a clamped and an unclamped layout of the same text were
  swapped. A missing key field gives a wrong layout that depends on history - exactly the class the reviewer
  warned about.
- zed#67369 (open), after zed#60721/#60722: min-content of wrapping text was reported as one-line width; earlier
  stack bumped Taffy so its measure cache is keyed on available space, needed once text answers probes differently.
- Truncation history: zed#46914 "Fix utf8 slicing panic in `truncate_line`" (2026-01-15) - char-index arithmetic
  sliced inside a UTF-8 char; zed#59928 "`.truncate()` text can get permanently stuck as ellipsis-only after a
  conditional re-render" (closed 2026-06-25); zed#42092 / zed#42116 (closed 2025-11) earlier truncation rewrites;
  zed#52496 panic on non-char-boundary `FontRun.len`.
- zed#59928 (https://github.com/zed-industries/zed/issues/59928): truncated text stuck as ellipsis-only after a
  conditional re-render in a list; the reporter suspected a probe at `Definite(0)` before widths resolved. This is
  the class the `final_layout` flag closes: text kept the lines of a sizing probe and painted them in the final
  bounds (`elements/text.rs:651-654`, `:774-785`).

## (c) Peers compared

| Peer | Cache key comes from | Invalidation | Measure reuse | Scale change |
| --- | --- | --- | --- | --- |
| Taffy | per-node `Cache`, 1 final + 9 measure slots keyed by known dims and available space (`references/taffy/src/tree/cache.rs:10`, `:210`, `:272-358`) | host calls `mark_dirty`, which clears the node and its ancestors | slot hit on equal input | host's problem |
| GPUI (new) | element-ID path + ordinal (`taffy.rs:151-159`); measured leaves add an explicit `K: PartialEq` key | style compared field by field (allow-list macro), children compared, key compared; dirty marks ancestors | Taffy's slots; text moves its shaped lines forward on reuse | whole cache cleared (`taffy.rs:218-228`) because styles are in device px |
| Blink LayoutNG | dirty bits set by style/DOM mutation (tracked), then `ConstraintSpace` compared: `kHit`, `kNeedsSimplifiedLayout`, `kNeedsLayout` (`references/chromium/third_party/blink/renderer/core/layout/layout_utils.cc:176-200`); a separate `MeasureCache` of 8 entries for measure passes (`measure_cache.h:33`, `measure_cache.cc:13-45`); 58 `TEST_F`s in `layout_result_caching_test.cc` | dirty bit, then size-based status; a box whose size did not change stops propagation | `MeasureCache::Find` | layout is in CSS px (LayoutUnit), DSF enters at paint |
| Flutter | `_needsLayout` + `constraints == _constraints` (`references/flutter/packages/flutter/lib/src/rendering/object.dart:2817-2870`, early exit at `+54`); relayout boundary when `!parentUsesSize \|\| sizedByParent \|\| constraints.isTight` (`+53`) | `markNeedsLayout` stops at a relayout boundary (`object.dart:2683-2700`) | intrinsics memoized in `_LayoutCacheStorage` and cleared on layout invalidation (`references/flutter/packages/flutter/lib/src/rendering/box.dart:1120-1156`) | logical px; DPR at compositing |

Truncation:

| Peer | Cut unit | Width source | Ellipsis style | Multi-line |
| --- | --- | --- | --- | --- |
| GPUI new | grapheme (`unicode_segmentation`), also across style runs | per-char advance sum, no kerning; guarded by a shaped fit check | run on the removed side of the cut (`line_wrapper.rs:577-614`) | own wrap replica on the last line (`:354-512`) |
| Blink | `ShapeResult::OffsetToFit` per line item, safe glyph boundary (`references/chromium/third_party/blink/renderer/core/layout/inline/line_truncator.cc:582-616`) | shaped | line (block) style: `EllipsisStyle()` returns `line_style_` (`line_truncator.cc:90-94`) | `-webkit-line-clamp` / block-ellipsis |
| cosmic-text | style sampled at grapheme starts only, so a span edge inside a cluster never splits shaping (`references/cosmic-text/src/shape.rs:862-880`) | shaped | first span's attrs, with a TODO calling it wrong for rich text (`shape.rs:1454-1460`) | `Ellipsize::End(Lines(n))` |
| Flutter | SkParagraph `ellipsis` (`references/flutter/packages/flutter/lib/src/rendering/paragraph.dart:50`, `:376`) | shaped | paragraph style | `maxLines` |

Parley, which we shape with, splits a shaping item at the char where a shaping-relevant style changes (size,
locale, variations, features, spacing), not at a grapheme boundary (`references/parley/parley/src/shape/mod.rs:139-152`).

## (d) Our current state

Layout cache (A):
- The tree is retained and never rebuilt (ADR-0014 "Decision", `docs/adr/0014-layout-runs-on-a-retained-tree-in-parallel-islands.md:61-70`).
  ADR-0014 rejected "keep a `TaffyTree` across frames" (option 1, `:46-47`) and cited GPUI clearing its tree every
  frame (`:52`, `references/zed/crates/gpui/src/taffy.rs:55`). GPUI's 4ad1a22 has now done option 1; the other
  faults ADR-0014 listed (no boundaries, no `calc()`, 560-byte style copies) remain in GPUI.
- Node identity is position + key + component type from the reconciler (ADR-0014 `:63`), not a hash of element-ID
  paths. GPUI's ordinal matching of ID-less elements (a wrong match costs only cache) is what our reconciler already
  does by key and position.
- Per-node cache keyed by what the node read (`crates/gui/src/layout/engine/cache.rs:1-17`, `Reads` `:53-79`,
  `Key` `:81-151`): stricter and looser than Taffy's. Looser: parent-size axes only if read; a width probe ignores
  height when the node does not read it. Stricter: exact bits, so `-0.0`/`0.0` miss rather than answer for each other.
- Measure reuse: a leaf whose answer is a function of width (`MeasureReads::TEXT`, `crates/gui/src/layout/engine/mod.rs:242-276`)
  keeps its last two widths in place (`cache.rs:209-215`, `:753-764`), used at `engine/mod.rs:2235-2251`.
- The "key" of a measured leaf is the leaf value itself: `Leaf` is a closed enum (Text, Image, Input) compared by
  `PartialEq` with paint taken out (`crates/gui/src/layout/leaf.rs:13-49`, `Leaf::measuring` `:52-86`,
  `same_but_objects` `:93-125`; paint fields stripped by `ResolvedText::shape`, `crates/gui/src/style.rs:1822-1833`).
  The patch compares it (`crates/gui/src/layout/patch.rs:1703-1711`) and feeds `leaf_changed` into
  `Node::settle` (`patch.rs:463-468`). So we already have keyed measure reuse, and the key is a whole value with a
  deny-list of paint fields: a new field is in the key by default (fails toward re-measuring). GPUI's
  `TextMeasure::reuse_measurement` is a hand-written allow-list (`elements/text.rs:617-625`); a forgotten field
  is a stale size, which is exactly gpui#216 (line clamp missing from a cache key).
- When the comparison runs: only when the node is patched, which happens when its build reran because a signal it
  read changed (the reactive layer decides when; value equality decides whether). That keeps "a read invalidates
  one phase of one node": a text whose signal changed but whose measuring value is equal (a colour change) dirties
  nothing in layout.
- Propagation stops early: `settle` (`engine/mod.rs:1337-1350`) lays a changed node out alone at the size its
  parent fixed (Flutter relayout boundary) or for every answer it gave, compared with the old
  (`NodeCache::take_check`, `cache.rs:803-829`), and the parent lays out again only if one differs (Blink). GPUI
  always marks ancestors dirty (zed#67222 body: "Invalidating a node also invalidates its ancestors").
- Probe vs final: our `Measure::measure` is `&self` and pure (`leaf.rs:281-283`); shaped lines live in the
  `TextSystem` keyed by piece hash and breaking width, and paint asks at the final width. There is no shared cell a
  probe can overwrite, so zed#59928's class (probe lines painted in final bounds) has no carrier here.
- No user-supplied measure closure exists: `Measure` is implemented only for `Leaf` (`leaf.rs:251`). GPUI's
  motivating problem ("the function is a new closure every frame, so there is no way to tell whether it would
  measure the same", zed#67223) does not arise.
- Scale factor: layout runs in logical px (`Measured` doc, `engine/leaf.rs:27-36`); text is measured without
  hinting on macOS (`crates/gui/src/text/mod.rs:2488-2493`, hinting decided at draw). A scale change sets
  `structure = true` so scroll offsets and translations snap to the new pixels (`crates/gui/src/layout/mod.rs:1900-1904`,
  `Seen` `:716-737`) and placement re-rounds (`layout/place.rs:712`, `:945-959`); measure caches are kept, which is
  correct because nothing measured depends on the scale. GPUI must clear everything because it snaps styles and
  measured sizes to device px before layout (`taffy.rs:740-742`, `:766-790`). Caveat: on Windows/Linux the draw
  path hints below 2x (`text/mod.rs:2491`); if hinting ever changes advances used by measure, scale would enter
  the key. Today it does not (measure path takes no scale).
- Fonts: the collection is built once per process (`crates/gui/src/text/fonts.rs:211-236`); there is no runtime
  `add_fonts`, so GPUI's `font_generation` key has no counterpart yet. Missing, not needed until such an API exists.
- Referee: `GUI_COLD_CHECK=1` builds each frame cold and compares (`crates/gui/src/app.rs:1945-1951`, ADR-0014
  "Debug checks" `:116-119`); the cold frame shapes text from nothing and leaves live text caches untouched
  (`crates/gui/src/engine.rs:4623-4638`). It is independent of both the layout cache and the shaping cache, which
  answers the zed#67223 reviewer's point (their referee shares the measure code and the line-layout cache).

Truncation (B):
- Cuts by shaped "units": whole grapheme clusters, a ligature's clusters together, inline boxes
  (`crates/gui/src/text/mod.rs:3579-3624`, `Units::fill` `:3289-3350`), visually for `text-overflow`
  (css-overflow-3, `visual_keep`) and as a logical prefix for block-ellipsis / line clamp (css-overflow-4,
  `block_ellipsis` `:1344-1430`, `logical_prefix`, `visual_keep` `:1450-1459`), with a shaped-alone fit of the kept prefix (`kept_fit`).
  Widths are shaped advances, not per-char sums, so GPUI's "skip when the shaped text fits" guard is unnecessary.
- Ellipsis style is the paragraph's (`ellipsis_width(t)`, `text/mod.rs:1661-1665`), as Blink's `EllipsisStyle()`.
  The verdict reference is Chrome (D185), so GPUI's "affix takes the removed run's style" would be a regression vs
  Chrome; reject.
- Tests: `a_cut_keeps_or_drops_whole_grapheme_clusters` (`crates/gui/src/text/tests.rs:2065-2093`, combining
  mark, LTR and RTL, widths 20..160), `an_rtl_ligature_at_the_cut_is_kept_or_dropped_whole` (`:2713`), giant
  clusters across runs (`:2582-2660`), padding of dropped runs (`:2746`, `:2877`, `:3105`), multi-line clamps
  (`:2257-3707`), Thai (`:5682`).
- Gap (PLAUSIBLE, not run): units join only ligature continuations within one glyph run. Parley splits a
  shaping item at a char where size/locale/features/variations/spacing change (`parley/src/shape/mod.rs:139-152`),
  so a span edge inside a grapheme (e.g. a size or letter-spacing change between `e` and U+0301, or inside a ZWJ
  emoji sequence) gives two clusters in two runs, and `units` would offer a cut between them. GPUI tests this
  ("Styling can split a cluster, but must not create a truncation opportunity", `line_wrapper.rs:1121-1122`);
  cosmic-text avoids it by sampling attrs at grapheme starts. Our tests cover a combining mark in one run only;
  ZWJ, flags, skin tones, kana voicing and prepended marks (GPUI's cluster list, `:1076-1083`) are not tested.

## (e) Gap table

| Idea (GPUI) | Guarantee it buys | Cost | Us |
| --- | --- | --- | --- |
| Layout nodes kept across frames | warm Taffy cache | path-hash scopes, free list, eviction | have (retained tree, ADR-0014), stronger |
| Style compared before reconversion | no dirty on equal style | per-field compare | have (setter compares, ADR-0014 `:63-65`) |
| Allow-list `LayoutStyle` macro: conversion reads only compared fields | a layout field cannot be forgotten in the compare | macro | have in spirit: deny-list of paint fields, new fields default into the key |
| Keyed measure `request_keyed_measured_layout` | closure leaves stay cached | app enumerates every input; stale key = wrong size | have for all leaves (leaf value is the key); no closure leaves exist |
| `reuse` hook moving shaped lines forward | no reshaping on reuse | `Rc` dance | have (shaping cache by piece hash) |
| `final_layout` flag | probe output never painted | flag per measure | have by construction (pure measure, no shared cell) |
| KeyedMeasure in one Box, replaced in place | 0 allocs on steady frames | downcast | n/a (no boxed closures); our measures are in-place `[Option; 2]` |
| Cache cleared on scale change | no device-px stale sizes | full relayout on display move | not needed: logical px; scale re-rounds placement only |
| `font_generation` in key | remeasure on font add | one counter | missing; not needed until a runtime font API |
| Cached-vs-rebuilt randomized referee | cache never changes output | 2 windows | have, more independent (`GUI_COLD_CHECK`, cold shaping) |
| Eviction under id churn bounded | memory stays one frame | free list | have via reconciler unmount; measure count gate in `score.py --measure` |
| Grapheme-safe cut | no split cluster | segmentation | have within a run; partial across style runs (PLAUSIBLE gap) |
| Cut test set: ZWJ, flags, skin tone, kana, prepended | class coverage | tests | partial (combining mark, RTL ligature only) |
| Affix style from removed run | rich-text affix matches neighbour | run surgery | reject (Chrome uses line style; ours matches) |
| Trim trailing whitespace/punct before affix | no "foo ,…" | small | have whitespace (`visual_keep` trims); ASCII punctuation not trimmed, Chrome does not either: reject |
| Middle truncation (2/3 front) | path-like labels | new mode | missing; not in CSS; port lane only if a shadcn component needs it |
| Multi-line truncate from Start | n/a | | GPUI itself falls back to flat budget; not CSS; reject |

## (f) Mental-model analysis

Models chosen: Inversion, Trade-offs (explicit key vs tracked dependency), Second-order thinking; challenged by
Gall's Law.

Inversion: how would a cache give a wrong size here?
1. A field that changes the measure is missing from the key. GPUI hit this (gpui#216). Ours: `Leaf` equality is
   whole-value minus a deny-list of paint fields (`style.rs:1827-1833`, `leaf.rs:52-86`). To fail, someone must
   strip a layout-relevant field in `shape()`/`measuring_run`, or put a layout input outside `Leaf` (a global read
   by measure, e.g. a runtime font set, a hinting mode at measure time). The cold check catches it only if a
   scenario toggles that input while the node stays mounted; the cold frame shapes from nothing so it does see the
   difference. Concrete holes: (a) a future `add_fonts`; (b) a future scale-dependent measure (hinted advances).
   Both are globals, so a key field would not be the fix anyway: the fix is to clear the layout and shaping caches
   on that global's change, as GPUI does for scale.
2. The reactive layer skips the patch, so equality never runs. That is the "missed write" class the cold check is
   built for (AGENTS.md: cold path independent enough to detect missed writes). Covered.
3. A probe's result is used as the final one. No carrier: pure measure (d).
4. A cut splits a cluster: only across a parley item split (d, gap). The cold check cannot catch it: cold and live
   use the same cut code. Needs a property test (generator over cluster x run-split x width), as GPUI wrote.

Trade-offs, explicit key vs tracked dependency:
- Explicit key (GPUI): works in immediate mode where nothing is tracked; cost moves to every author of a measured
  element, who must name every input (zed#67224's editor key needs a hand-maintained block-map version). Failure is
  silent and history-dependent (reviewer on zed#67222).
- Tracked dependency (Blink dirty bits, Flutter `markNeedsLayout`, our signals): the engine knows what was read;
  no author obligation; failure is a missed tracking edge, which a cold rebuild exposes.
- Ours is the hybrid: tracking decides when to look, value equality decides whether anything changed. It keeps
  the author burden at zero for built-in leaves. If we ever expose a custom measured leaf, the measure should be a
  `PartialEq` value (data, like `Leaf::Image`) or read its inputs through signals inside the layout phase, never a
  closure plus a hand key.

Second-order effects of adopting GPUI's API anyway:
- A second invalidation path beside signals: two sources of truth for one node's layout phase, breaking "a read
  invalidates one phase of one node" (a key change and a read can disagree).
- App code would supply keys, which joins the threat model: a key that lies is "app code built to defeat the
  engine" or ordinary wrong code? A constant `()` key (GPUI warns against it, `window.rs:6166-6168`) is an
  ordinary mistake that gives stale sizes, which the engine must survive (AGENTS.md threat model). We would owe a
  fault naming it, i.e. a debug re-measure check per keyed leaf. More machinery for a guarantee we already have.
- Clearing on scale change (if copied) would turn every display move into a full relayout of every window: a perf
  trade with no guarantee bought, since we are scale-independent.

Challenge (Gall's Law: complex systems that work evolve from simple ones): GPUI's design is the simpler
evolution of an immediate-mode engine, and its numbers are large (-57% scrolling text). Does that argue for
copying? No: the 57% comes from not re-measuring unchanged text, which our retained tree already never does; the
simple system that works for us is the existing one. The lesson that survives is their tests: the cluster set, the
run-split-inside-cluster case, the eviction bound under id churn, and "measured again only when its key changes"
as a counted assertion. Confidence: high for A (reject API), medium for the B gap (PLAUSIBLE until a PoC runs).

## (g) Recommendations

1. Keyed measure API: **reject**. We have keyed reuse for every leaf via `Leaf` value equality, with
   fail-safe defaults and an independent referee. Revisit if a component needs a measure closure (chart axis
   labels, auto-height editor with a version counter); then add a `Leaf` variant holding a `PartialEq` value, or
   a measure that reads signals in the layout phase. Evidence that would change it: a port task that cannot
   express its size as data.
2. Layout nodes kept across frames, style compare, free-list eviction: **already have** (ADR-0014). Nothing to
   adopt. Evidence to change: a `score.py --measure` count showing unchanged leaves re-measured.
3. Cache clear on scale change: **reject**. We are scale-independent at layout. Adapt only the rule: any global a
   measure reads (font set, hinting, text settings) must bump a generation that clears layout and shaping caches.
   Evidence: a measure path that takes `scale` or a runtime font API (then add the generation in the same task).
4. `final_layout` flag: **reject** (no carrier). Keep `Measure::measure(&self)` pure; record that as the rule in
   ADR-0019/0014 so a future leaf does not add a shared cell.
5. "Measured again only when the input changes" as a counted test: **adopt** as a test pattern (GPUI
   `taffy.rs:1377-1413`, `:1483-1533`): a text leaf re-rendered with equal measuring value runs zero measures; a
   colour-only change runs zero; a clamp toggle runs again. We likely have pieces in `score.py --measure`; check
   and add if missing.
6. Grapheme-safe cut across style runs: **adopt the guarantee, adapt the mechanism**: in `units`, join a cluster
   to the previous unit when its start is not a grapheme boundary of the content (unicode-segmentation or
   parley's own analysis), not only on ligature continuation. First a PoC test: a size change at U+0301 and
   inside a ZWJ sequence, truncate at every width, assert no cut between a base and its marks.
7. Cluster test set: **adopt** GPUI's list (`line_wrapper.rs:1076-1083`) into our cut tests for truncate and
   clamp, LTR and RTL.
8. Affix style from the removed run, ASCII-punctuation trim, Middle truncation, Start multi-line: **reject**
   (not Chrome's behaviour; verdict floor is Chrome per D185). Revisit Middle if a shadcn/React reference shows
   middle ellipsis (it does not in CSS).

## (h) Proposed tasks

| Task | Lane | Size | Acceptance check |
| --- | --- | --- | --- |
| TEXT-CUT-CLUSTER: no cut inside a grapheme split by a shaping style run | engine (text) | S | PoC test fails first; then a seeded test over {combining mark, kana voicing, skin tone, flag, ZWJ, prepended mark} x {run split at every char inside the cluster} x widths, truncate and clamp, LTR/RTL: glyph bases == marks and no unit boundary inside a cluster; existing cut tests pass |
| LAYOUT-MEASURE-COUNT: counted "re-measure only on change" tests | engine (layout) | S | text leaf: equal re-render 0 measures, colour change 0, clamp toggle >0, width change >0; also plain and `GUI_COLD_CHECK=1`; a broken variant (force `leaf_changed = false` on content change) is caught by the cold check |
| MEASURE-GLOBALS-RULE: document that a measure reads only the leaf value; any global (font set, hinting) goes through a generation that clears layout and shaping caches | architect (ADR-0019/0014 note) | XS | ADR text plus a debug assertion or lint that `Measure::measure` takes no scale; filed only when a runtime font API is planned |

Do not change `docs/decisions.tsv` or `docs/issues.tsv` from this note; the owner files the tasks.
