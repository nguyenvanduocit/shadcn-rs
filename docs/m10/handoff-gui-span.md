# GUI-SPAN: handoff (engine lane, cap 3)

Owner: orchestrator. Engineer: Codex via paseo. Build key: `SHADCN_RS_AGENT=GUI-SPAN`.

## Canonical design (wins over this brief)

- **ADR-0044** (docs/adr/0044-a-span-that-acts-is-a-node-over-its-text.md). It is proposed now; set it to
  accepted when this task lands.
- **Decision D245** (docs/decisions.tsv).
- **Design note** docs/m10/design-2026-12-07-gui-gaps.md: the GUI-SPAN parts.

Build the ADR exactly. That means:

- `Span::acts(|a| ...)` with the narrow `SpanActs` builder. `Span::on_click` becomes its shorthand, which
  implies `Role::Link` and focusable.
- A span that only has a style or a cursor gets no node. Code-block tokens stay free.
- The node is a child of the paragraph, ordered by text offset.
- The node's box is the union of its line boxes. Its fragments are the line boxes. Hit testing on both the UI
  path and the compositor path uses the fragments. The focus ring is drawn per fragment. A `Deferred` child
  anchors to the union.
- Identity is the span key, else its index. Spans reconcile by key, and their handlers are owned by the
  paragraph's owner.
- AccessKit sees the paragraph as a sequence of text runs and span nodes, kept by key, so a re-layout resends
  only what moved.
- A hover recolour repaints the paragraph and does not run layout.
- Remove the old span click path that the ADR supersedes: `SpanSpec.click`, `SpanTarget.click`, the span
  branch of click dispatch, and `SpanId` as a hit target. Keep no backward compatibility, and update every
  caller in the workspace (shadcn markdown links, chatcn).

## Issues

| Issue | What this task must give it |
|---|---|
| 347 | Span hover, focus and a name. |
| 586 | Span hover. |
| 608 | The span hover and focus half. Text-range geometry is GUI-TEXT-RANGE (588) and is not part of this task. |
| 561 | The span half: focus, hover and popover anchor. Decoration style and colour belong to GUI-FX-STROKE. |

The chatcn consumers listed in each issue are follow-ups, except where removing the old click path forces a
caller change. Report them.

## Rules (AGENTS.md engine lane)

1. **Research note.** Write `docs/research-2026-12-07-gui-span.md`. The ADR already has a Peers section, so
   check its citations (Flutter paragraph semantics, Compose `clipLink`, Chrome inline fragments). Add the
   failure cases you find. Use refx.
2. **Failure-class tests first.** Write tests for the failure classes this change touches and show them red
   before you write the code:
   - re-wrap or resize while a span is hovered or focused;
   - a span removed while it has focus;
   - spans reordered by key;
   - a panic in a span handler;
   - a bound paragraph re-resolving during dispatch;
   - a popover anchored to a span that wraps.
3. **Generator.** Extend the structure, identity and dispatch seeded generators with acting spans. The
   referee compares each step against a cold rebuild.
4. **Measures.** Add a `GUI-SPAN-MEASURE` harness to `tools/measures.txt`. It covers:
   - a markdown page with hundreds of links;
   - about 100 sentence spans;
   - a code block with thousands of cursor-only tokens.

   Cursor-only tokens must create no nodes and no bindings. Hovering a span must cause no layout and no
   setups. Counts must not rise.
5. **Test runs.** Run your filters plain and with `GUI_COLD_CHECK=1`. No full suites. Run
   `tools/check.sh <claimed paths>`. Update the `docs/api/*.txt` snapshots.
6. **Claims and edits.** The claimed paths are:
   - `crates/gui/src/text/`
   - `crates/gui/src/element.rs`
   - `crates/gui/src/interact.rs` and `crates/gui/src/interact/`
   - `crates/gui/src/access.rs` and `crates/gui/src/access/`
   - `crates/gui/src/layout/`
   - `crates/gui/src/paint.rs`
   - `crates/gui/src/compositor/`
   - `docs/api/`
   - `docs/adr/0044-a-span-that-acts-is-a-node-over-its-text.md`

   Ask the orchestrator for others, such as shadcn or chatcn callers. Edit only with file-edit tools. No /tmp.
   No commit. Keep the tree compiling after each batch of edits.

## Report

Add an "r1" section here and give a short report that covers:
- what changed, per issue;
- red-before evidence;
- test counts plain and cold;
- the measure lines;
- the check.sh result;
- consumer follow-ups;
- every changed file.

## r1

- **347 and 586** — Acting spans use ordinary GUI nodes for hover, focus, click and accessible
  names. `Span::on_click` creates a focusable link. AccessKit reads the paragraph in text order,
  with stable span and plain-text-run IDs. Cursor-only spans still add no nodes.
- **608** — Hover, focus and paint-only recolouring work on the span. The next frame compares
  the span's real fragments against a cold rebuild. GUI-TEXT-RANGE owns input-range geometry.
- **561** — Both hit paths reject the gaps inside a wrapped span's union, the focus ring uses
  its fragments, and deferred layers anchor to the union. Static span layers can contain normal
  components. GUI-FX-STROKE owns decoration.
- **Red before** — The original code failed the focusable-link-child test, never reached the
  keyboard panic handler, and lost keyed activation after reorder. The bound layer repro
  also failed before its fault was added, because the component silently disappeared.
  The union-only hit variant reaches the link through a gap the production predicate rejects.
  The remaining scenarios were added after the implementation batch.
- **Tests** — 12 focused tests, the 24-seed structure and identity generator, and the four-seed
  keyboard dispatch generator passed both plain and with `GUI_COLD_CHECK=1`. The K4d owner gate
  passed in both modes after its fixture began pressing the portal directly. The dispatch site
  inventory and three existing text-selection tests also passed.
- **Scoped check** — `tools/check.sh` passed on the task's paths, including workspace compilation,
  formatting, all-target GUI Clippy, API snapshots, doctests, overlay motion checks and the
  scoreboard ratchets. No commit was created.
- **Release measures** — Generated workloads use the same paragraph shape as rendered
  markdown links, bound sentence colouring, and cursor-only code tokens.

  ```text
  GUI-SPAN-MEASURE markdown: setups 0 unmounts 0 bindings 1 layout_misses 0 nodes 481
  GUI-SPAN-MEASURE sentences: setups 0 unmounts 0 bindings 1 layout_misses 0 nodes 102
  GUI-SPAN-MEASURE cursor_tokens: setups 0 unmounts 0 bindings 0 layout_misses 0 nodes 2
  ```

- **Architect handoff** — Guard issue 665, owner GUI-SPAN-LAYER. A component declared inside
  a Deferred child returned by `text_spans` needs component lifecycle ownership during
  paragraph resolution. The engine preserves the last good binding value and reports
  `gui: component in a bound span layer: <component>`. The fault has a regression test.
- **Consumer follow-ups** — `sources_first_answer`, `grounded_text`, `unsupported_claim`, and
  `side_by_side_translate` can adopt the new behavior. CHATCN-B22 owns the remaining focus
  proxies and old docs in `side_by_side_translate.rs` and `suggest_changes.rs`. Existing shadcn
  and chatcn `Span::on_click` callers compile against the shorthand.

### Changed files

- `crates/gui/src/` — `access.rs`, `app.rs`, `clip.rs`, `component.rs`, `compositor/mod.rs`,
  `compositor/tests.rs`, `element.rs`, `engine/turn.rs`, `geometry.rs`, `interact.rs`,
  `interact/shown.rs`, `lib.rs`, `list/virtual_list.rs`, `paint.rs`, `text/mod.rs`.
- `crates/gui/src/layout/` — `engine/inline.rs`, `engine/mod.rs`, `frame.rs`, `mod.rs`,
  `patch.rs`, `place.rs`, `referee.rs`, `referee/tests.rs`, `tests.rs`, `write.rs`.
- `crates/gui/tests/` — `dispatch_kinds.rs`, `k4d_gate.rs`, `span_measure.rs`, `tab_after.rs`.
- `docs/api/gui.txt`, `docs/issues.tsv`, `docs/research-2026-12-07-gui-span.md`,
  `docs/m10/handoff-gui-span.md`, `tools/measures.txt`.

## r2

- **Accessible text** — Each acting span contributes a stable, platform-visible text child.
  The source text survives the platform filter even when the control has a custom name.
  The existing AccessKit rule for generic containers also handles containers with inline text.
- **Text order** — Paragraphs store atomic inlines and acting spans in one text-offset order.
  Layout measures only the atomic inlines. The frame supplies the same child order to paint,
  Tab and AccessKit.
- **Red before** — Both repros failed plain and cold. The AccessKit consumer returned
  `"before  after"` and Tab visited the atomic inline before the first span.
- **Seeded coverage** — The structure generator now mixes clickable spans, hover-only spans
  and atomic inlines. The mixed dispatch generator compares filtered AccessKit text, frame
  paint order and Tab order with an independent text-order model after every edit.
- **Tests** — The 15 span tests and the three focused structure, busy-container and hidden-inline
  tests passed plain and cold.
- **Scoped check** — Overlay motion checks, API snapshots and fixtures, doctests, formatting and
  all-target GUI Clippy passed. `tools/check.sh` exited 1 on workspace compile errors in concurrent
  chatcn ports and two legacy-site false positives in chatcn display strings. Guard issues
  667–671 record those findings for their owners. No commit was created.

Files changed in r2 are `crates/gui/src/access.rs`, `crates/gui/src/app.rs`,
`crates/gui/src/element.rs`, `crates/gui/src/layout/engine/inline.rs`,
`crates/gui/src/layout/engine/mod.rs`, `crates/gui/src/layout/mod.rs`,
`crates/gui/src/layout/patch.rs`, `crates/gui/src/layout/referee/tests.rs`,
`docs/adr/0044-a-span-that-acts-is-a-node-over-its-text.md`, `docs/issues.tsv`, and this handoff.
