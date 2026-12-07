# GUI-TEXT-RANGE: geometry and marks for a text range (issues 588, 608)

Architect, 2026-12-08. Decision D258. Lane: **engine** (layout output and dispatch contract; cap 3). This note is
canonical for task GUI-TEXT-RANGE. It extends ADR-0044 (D245): that ADR's "Out of scope" section moved input
ranges and squiggles here. GUI-FX (D244 §3d) supplies the decoration styles.

## Goal, invariant, owner, workload

- **User-visible goal.**
  - chatcn prompt-lint draws a wavy underline under flagged text in a textarea, with a hover card and a gutter
    mark per flagged line (588).
  - prompt-variables highlights `{{name}}` inside the template (588).
  - Writing elements can anchor UI to a range of a paragraph that is not a span (the geometry half of 608).
- **Invariant.** A range's rectangles and marks always describe the text as the frame presents it: after an
  edit, a re-wrap, a width change, field scroll (including scroll the compositor ran ahead) and IME
  composition. A range that no longer names the text it named is **stale**. A stale range gets no rectangles,
  no mark and no a11y flag. It is never moved onto other text.
- **Owner.** gui. The text layout is in `text/`, the field and its edit log in `edit.rs`, paint in `paint.rs`,
  a11y runs in `text/access.rs`, and acting mark nodes reuse the ADR-0044 span node path in `layout/` and
  `interact.rs`.
- **Workload.**
  - A 10,000-line textarea with 2,000 lint marks, edited at typing rate.
  - A paragraph page with 100 anchored ranges.
  - A steady frame does no range work.

## 1. API

```rust
/// Bytes of a text node's text, tied to the revision it was computed against.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextRange { pub start: usize, pub end: usize, pub revision: Option<u64> }
impl TextRange {
    pub fn new(r: Range<usize>) -> Self;                 // current text (revision None)
    pub fn at(revision: u64, r: Range<usize>) -> Self;   // input value at `revision` (TextField::revision)
    pub fn from_chars(text: &str, r: Range<usize>) -> Self;  // char indices
    pub fn from_utf16(text: &str, r: Range<usize>) -> Self;  // JS/LSP offsets (ported linters)
}

/// A handle to a text node's laid-out text: a paragraph (`text`, `text_spans`) or an input.
pub struct TextRef;  // TextRef::new(); attached with `.text_ref(&r)` on Text and TextInput
impl TextRef {
    /// One rect per visual line and per contiguous visual run, in the node's text-box space (an input's text
    /// laid out unscrolled). Ordered by line, then by x. Empty when stale, hidden by a clamp, or unmounted.
    pub fn rects(&self, r: TextRange) -> Vec<RangeRect>;
    /// `r` mapped to the current text: `None` when it is stale.
    pub fn map(&self, r: TextRange) -> Option<TextRange>;
    /// The line boxes the range touches (for gutters), same space.
    pub fn lines(&self, r: TextRange) -> Vec<LineBox>;
}
pub struct RangeRect { pub bounds: Bounds, pub line: u32, pub rtl: bool }
pub struct LineBox { pub line: u32, pub top: f32, pub height: f32, pub baseline: f32 }

/// Marks: paint-only decorations over ranges, for inputs and paragraphs alike.
impl TextInput { pub fn marks(self, f: impl Fn() -> Vec<TextMark> + 'static) -> Self; }
impl Text      { pub fn marks(self, f: impl Fn() -> Vec<TextMark> + 'static) -> Self; }
pub struct TextMark {
    key: MarkKey,                          // identity across resolutions (as a span key)
    range: TextRange,
    line: Option<TextDecoration>,          // GUI-FX style (wavy/solid/dotted/dashed), colour, thickness
    fill: Option<Color>,                   // background behind the glyphs (prompt-variables)
    meaning: Option<MarkMeaning>,          // Spelling | Grammar | Suggestion | SearchMatch, for a11y
    acts: Option<SpanActs builder>,        // ADR-0044 node over the mark's fragments (hover card)
}
```

**Offsets.**
- **Input:** bytes of the field value, without the composition.
- **Paragraph:** bytes of the concatenated span text. An inline child takes no bytes; the engine maps past
  `text::OBJECT`.

**Normalisation.** A boundary that falls inside a grapheme cluster, or inside a code point, snaps outward to the
cluster edges of the shown text. This is defined behaviour, not a silent change.

**Faults.** At the current revision, `end < start` or `end > len` is a fault naming the call site. The mark is
then treated as stale. Nothing panics.

**Validity across edits.** The engine maps a range from its revision to the current one through the field's
edit log. `TextField` keeps one `Change{at, removed, inserted}` per revision for the last 256 revisions. The log
is a bounded ring (class 13).

| Edit relative to `[start, end]` | Result |
| --- | --- |
| Strictly before | Shift by `inserted - removed` |
| Strictly after | Unchanged |
| Overlapping, or touching either boundary (typing at a word's edge changes the word) | Stale |
| `set_text`, or a revision older than the ring | Stale |

This is Chromium's rule for content-dependent markers: spelling and grammar markers are dropped when their text
is edited. It is used instead of Flutter's re-matching of late spell-check results by text, which can move a
mark onto other text (see Peers). A paragraph has no log: its ranges always name its current content.

**Wrapping and scrolling.** Rects and line boxes are in text-box space, so scrolling never changes them. A
re-wrap, a new width, a reshape, a text change, a case transform or a new clamp changes them.

**Reactive read.**
- Each `TextRef` owns a `geometry` version signal. The node's layout phase bumps it only when a hash of its
  laid-out text changes. The hash covers the shaped piece hashes, the width, the cut and the case mapping.
- `rects`, `lines` and `map` read that signal. For an input they also read the field's value revision.
- So a read invalidates the phase of the node whose binding made the read, and nothing more:
  - **paint** (a gutter drawn in a canvas): one repaint;
  - **layout** of another node: one more layout pass in the same frame, within the existing pass budget, as
    `ScrollHandle::on_layout` does today (`scroll.rs:732`);
  - **build:** a rebuild of that binding.
- A node that reads its own `TextRef` in its own build or layout gets the fault `text-geometry-self-read`,
  naming the site. That read would be a cycle.
- One `TextRef` on two mounted nodes is a fault, the same rule as a duplicate `node_ref`.

## 2. Who draws annotations: the engine

Squiggles, fills and per-range hover are drawn by the engine from `marks`. Apps do not draw them from geometry.
The reasons:

1. **Scroll.** An input's text scrolls under a content transform that the compositor moves ahead of the UI
   thread (`interact.rs:3855-3857`: "what the compositor scrolled since the commit included"). An app overlay positioned from
   geometry trails the text by at least one frame while a textarea scrolls. Marks are recorded in the input's
   content chunk ([`Placed::field`], `paint.rs:2819`), so they move with the text by construction.
2. **One judgement (class 26).** The input paint already draws selection and composition rects from
   `TextSystem::selecting` (`paint.rs:3388-3423`, `text/mod.rs:2030-2048`). It already draws underlines with
   skip-ink, font-derived thickness and wave phase (`text/mod.rs:3788-3800`, `DecorationPattern`
   `:3876-3895`). A mark is drawn by the same two paths:
   - its fill uses `selecting(range)` boxes, drawn under the glyphs;
   - its line is handed to the text draw as an extra decorating range, the way a span's GUI-FX decoration is.

   An app-side overlay would be a second geometry and decoration path.
3. **Accessibility** needs the marks anyway (section 4). Geometry alone cannot carry them.

**Layer order** (Chromium `highlight_overlay.h:28-35`, from bottom to top):
1. mark fills, in mark order;
2. selection fill;
3. glyphs;
4. mark lines, in mark order;
5. composition underline;
6. caret.

**Paint-only properties.** A mark carries only paint properties: line, fill and a11y meaning. It can never
reshape text. That is the difference from Flutter's `misspelledTextStyle` span restyling, which can reflow.

A mark change repaints the node and does not lay it out. The one exception is acting marks: when their key set
or ranges change, the node re-places their fragments. This is the node's layout step with the shaping cache hit,
O(lines in the changed ranges), the same as an ADR-0044 span node.

**Acting marks (hover card).**
- `acts` attaches an ADR-0044 node over the mark's fragments, keyed by `MarkKey`.
- Its fragments live under the field's content transform, so the compositor hit table scrolls them with the
  text. Hit testing uses fragments, not the union box.
- A `Deferred` child (the hover card) anchors to the union box.
- Inside an input, the node implies no role, no focus and no click. A press passes to the input, so it still
  places the caret, unless the app set `on_click`.
- Stale marks lose their node, through the same path as a removed span.

**Gutter.** prompt-lint places a gutter column next to an auto-growing textarea inside one shared scroll area
(shadcn Textarea `field-sizing: content`). The gutter reads `TextRef::lines` in its paint. Gutter and text share
one scroll transform, so the gutter is exact without per-frame work. A gutter beside a textarea that scrolls
internally is not supported (see Revisit).

**What 608 gets.**
- Pair highlighting is already done by span hover (ADR-0044).
- A range that is not a span gets a paragraph `mark` with `acts` and a `Deferred` child, or `rects` for custom
  drawing.
- Placing "Ask about this" over a user's selection in static text still waits for static selection (584,
  parked post-release).

## 3. Cost

- **Steady frame:** zero.
  - No binding runs.
  - No version is bumped: the hash is compared only when the node is laid out anyway.
  - The kept chunks are reused.
- **`rects(r)`:** O(log pieces + lines in r + clusters on its first and last lines). This uses
  `selection_boxes`' `partition_point` over pieces (`text/mod.rs:2058`) and parley `Selection::geometry_with`,
  which walks clusters only on the first and last lines (`parley/src/editing/selection.rs:562-563`). Mapping
  costs O(edits since the range's revision), at most 256.
- **Marks paint:** one `selecting` closure per paint, so the layout is looked up once for all marks. The cost is
  O(sum of lines over marks in the visible text). The node caches mark boxes keyed by (geometry version, marks
  resolution). A caret blink re-records the overlay chunk (`paint.rs:1790`) but recomputes no boxes.
- **Per edit:** the marks closure reruns only if it reads the value. A synchronous linter recomputes in the same
  frame. Async results arrive tagged with `TextRange::at(rev, …)` and are mapped, so they never flicker or
  misplace.

## 4. Accessibility (AccessKit)

- **TextRun splits.** The input's (and the paragraph's) `TextRun`s (`text/access.rs:20-50`) are also split at
  the boundaries of marks that have a `meaning`, so each run has uniform attributes.
- **Flags.** A run inside a mark gets `set_is_spelling_error`, `set_is_grammar_error`, `set_is_suggestion` or
  `set_is_search_match` (accesskit `lib.rs:1967-1974`). It also gets the `underline` text-decoration property
  for the mark's line (`lib.rs:847-848, 969-972`).
- **Positions.** Ranges become `TextPosition{node: run, character_index}` (`lib.rs:771-800`) through
  `TextRun::character_at` (`text/access.rs:51`).
- **Deltas.** A mark change re-sends only the runs of the lines it touches (ADR-0021).
- **Acting mark nodes.** They are not separate a11y nodes unless the app gives them a role. The run flag is how
  the mark is read, so the text is not read twice. A hover card is connected with `described_by` on the input.

## 5. Failure cases and rules

| Case | Rule |
| --- | --- |
| BiDi | Several rects per line, one per visual run, each with `rtl`. Ordered by line, then x. The range is logical. Flutter `text_painter.dart:1700-1702`; parley `geometry_with` emits a box at each gap in the visual run. |
| Graphemes | Boundaries snap outward to cluster edges. Half a ZWJ emoji selects all of it. |
| Ligatures | A boundary inside a ligature gets its proportional share, as the caret does (parley ligature cluster advances; our `select_cut` share, `text/mod.rs:2160-2170`). Flutter drops partial glyphs (`text_painter.dart:1707-1709`). We do not, because a squiggle under "fi" of "fix" must reach the "f". |
| Case transform (class 32) | Through `selecting`'s `display` mapping. A source grapheme that expands maps to all its display units. |
| Clamp or truncation | Hidden text has no rects (`text/mod.rs:2016-2018`). A mark over hidden text is not drawn, and its a11y run is `hidden`. |
| Empty range | One caret-wide rect at the position, as AccessKit's consumer always returns at least one box (`accesskit_consumer/src/text.rs:772-775`). Popovers can anchor to an insertion point. |
| IME preedit | Offsets are value offsets and map to shown offsets as the caret does (`edit.rs:436-485`). A mark whose interior or boundary touches the composition point is not drawn while composing, and its run is not flagged. Commit is an edit, so the touch rule makes it stale. The composition underline stays as it is (`paint.rs:3414`). |
| Password | Rects map through the masked `Shown` offsets. Marks draw over the bullets. They reveal no more than the length the bullets already show. |
| Stale after edit | The touch rule. A late async answer (class 19) is tagged with its revision and is either mapped or dropped. An answer for a disposed field is a no-op, because the `TextRef` is unmounted and has empty rects. |
| Marks closure panics (class 1) | Contained by the owner gate. The previous marks stay, and a fault names the site. |
| Re-entry (class 2) | A marks closure that writes the field value: the write lands for the next frame, as any paint-binding write does, and this paint uses the marks it got. |
| Disposal mid-flight (class 3) | Field or node disposed while a marks resolution is queued: dropped. |
| Setters (class 6) | `marks` set twice: the last wins. Value and closure forms follow `value::set`. |
| Identity (class 8) | Acting marks reconcile by `MarkKey`. A mark whose range shifts keeps its node and its open hover card. |
| Introduced later (class 9) | An out-of-bounds range appearing after mount gets the same fault as at mount. |

**Cold check and referee (class 11).**
- **Cold check.** A cold frame rebuilds marks and mapped ranges from the adopted field state (ADR-0041),
  including the edit log, and must match live. Compared: mark boxes, line pattern, acting-node fragments, a11y
  run flags.
- **Independent referee.** For every range, `rects` must equal, within one device pixel, the boxes computed the
  way `accesskit_consumer::Range::bounding_boxes` computes them (`accesskit_consumer/src/text.rs:776-830`), per
  line from our `TextRun` positions. Those positions come from `placed_units` in `text/access.rs`, a different
  path from parley `Selection::geometry`.
- **Broken variants that the referee and generator must catch:**
  - the mapping ignores an edit before the range;
  - the geometry version is not bumped on a width change;
  - fragments use the union box.

**Generator.** Extend the layout generator with seeded steps, each judged against a cold rebuild and the
referee:
- value edits before, inside, at the edge of and after marks;
- width changes;
- field scroll;
- composition start and commit;
- async marks at older revisions;
- a corpus with Hebrew/Latin BiDi, ZWJ emoji, "ffi" ligatures and German `ß` under uppercase.

The dispatch generator gains hover and press over acting marks while scrolling.

**Red tests first.** Write tests for classes 1, 2, 3, 6, 8, 9, 11, 13, 19, 26 and 32 as listed above.

**Measures** (`tools/measures.txt`, new `TEXT-RANGE-MEASURE`):
- a keystroke outside every mark runs 1 marks binding, 0 node setups and 0 shaping of untouched pieces;
- a caret blink runs 0 bindings and recomputes 0 mark boxes;
- 2,000 marks on a 10,000-line textarea have paint work proportional to the visible lines.

## Peers

- **Chromium.** The engine owns range markers and paints them per text fragment:
  - `HighlightPainter` collects spelling, grammar and custom-highlight markers for the fragment's DOM offsets
    (`references/chromium/third_party/blink/renderer/core/paint/highlight_painter.cc:458-491`);
  - it paints them as decorations (`:723-803`);
  - the layer order is fixed (`highlight_overlay.h:28-35`).

  This is the shape adopted here: engine-drawn, range-keyed, per fragment. Content-dependent markers are
  removed when their text is edited (DocumentMarkerController; not in our partial checkout).
- **Flutter.**
  - `TextPainter.getBoxesForSelection` returns several boxes for BiDi and drops partial glyphs
    (`references/flutter/packages/flutter/lib/src/painting/text_painter.dart:1700-1735`).
  - Spell check restyles spans with `misspelledTextStyle`, and when results lag it re-matches them to the new
    text (`widgets/spell_check.dart:122-135, 206-222`). That restyling can reflow. The re-matching heuristic can
    put a mark on different text, and our revision mapping does not.
- **parley.** `Selection::geometry_with` walks whole clusters per line, merges contiguous visual runs, and
  walks clusters only on the first and last lines
  (`references/parley/parley/src/editing/selection.rs:491-565`). We already use it in `selection_boxes`.
- **AccessKit.** `TextPosition` (`references/accesskit/accesskit/src/lib.rs:771-800`), the per-run spelling,
  grammar, suggestion and search flags (`:1967-1974`), and the consumer's `bounding_boxes`, which is our
  referee (`accesskit_consumer/src/text.rs:776-830`).

## Alternatives rejected

- **The app draws from geometry only.** It lags compositor scroll, needs a second decoration path, and leaves
  a11y flags unreachable.
- **Rich spans inside the input (Flutter).** Shaping-capable styles reflow on every lint answer. That turns
  the input into a rich-text editor, which no issue asks for.
- **Drop every mark whose revision differs from the current one.** Async marks flicker off on each keystroke.
  Mapping costs at most 256 steps and is a known rule.
- **Shift marks through edits inside them (custom-highlight style).** A lint mark then underlines a word it
  no longer judges.

## Files

| File | Change |
| --- | --- |
| `crates/gui/src/edit.rs` | Edit-log ring, `TextRange` mapping |
| `crates/gui/src/element.rs` | `TextRef`, `text_ref`, `marks` on `Text`/`TextInput`, `TextMark` |
| `crates/gui/src/text/mod.rs` | Range snapping, decorating ranges in the text draw, `lines` |
| `crates/gui/src/paint.rs` | Mark fills and lines in the input and paragraph paint, box cache |
| `crates/gui/src/layout/` | Geometry version, acting-mark fragments (ADR-0044 path) |
| `crates/gui/src/interact.rs` | Fragment hits under the field transform, press passes through |
| `crates/gui/src/text/access.rs` and `access.rs` | Run splits and flags |

chatcn callers move to marks after this lands: prompt_lint, prompt_variables, side_by_side_translate. That is a
port-lane follow-up.

## Revisit when

- An app needs a gutter beside a textarea that scrolls internally. Then add an engine-drawn edge mark in the
  field's leading inset, under the same content transform.
- Field data shows more than about 10,000 marks per node, or edits more than 256 revisions ahead of async
  answers.
- Static text selection (584) lands. Then a selection becomes a `TextRange` source for paragraph marks.
- RELEASE timing shows the marks paint over the performance-dx-lead's typing budget.
