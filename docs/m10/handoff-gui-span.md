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
