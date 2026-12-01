# Retaining an out-of-flow placement after an intrinsic edit

The engine owns the placement of a text box after an edit to its contents or to a descendant's style. The seven oracle cases involve an absolutely positioned box. Its containing block can reuse the geometry of intervening in-flow ancestors and still owe the positioned box a new layout.

* Blink's `MarkContainerChainForLayout` jumps from an out-of-flow object to its containing box and marks simplified layout there. This preserves the placement obligation when an intermediate object's geometry remains valid. See `references/chromium/third_party/blink/renderer/core/layout/layout_object.cc:1704-1714`.
* Taffy puts claimed candidates on a worklist, lays them out at the containing block's area, translates surfaced candidates and adds their overflow to that owner's union. See `references/taffy/src/compute/oof.rs:830-888`. A fresh Taffy tree therefore observes the new text or style on every placement.
* Servo passes collected boxes through temporary positioning contexts. The fragment establishing the containing block takes its boxes, lays them out, and processes newly surfaced descendants. See `references/servo/components/layout/positioned.rs:338-368`.

The common rule is to preserve the containing block's work independently of a normal-flow parent's size. CSS Positioned Layout §4 resolves an absolutely positioned box's used dimensions against its containing block. CSS Overflow §2.2 includes the eligible border boxes and visible overflow of boxes owned by that containing block. [Positioned layout](https://www.w3.org/TR/css-position-3/#abspos-layout) · [Scrollable overflow](https://www.w3.org/TR/css-overflow-3/#scrollable).

ADR-0042 adds a workload constraint. Rebuilding a thousand siblings to place one edited label defeats the indexed update. When the engine lacks a complete set of old answers for a positioned box, its existing reposition flag and containing-block slot carry that obligation. The oracle must continue comparing every box's location, size and overflow.

## Flow membership after a position switch

Taffy builds its grid item list by testing each direct child's own position at `references/taffy/src/compute/grid/mod.rs:334–350`. It collects out-of-flow candidates separately at lines 701–704 and 797–801. Blink marks the parent when adding or removing an out-of-flow child at `references/chromium/third_party/blink/renderer/core/layout/layout_object_child_list.cc:103–104` and lines 206–207. Its rationale at `layout_object.cc:1768–1788` is that the parent's inline items need to gain or lose an entry.

The retained engine can apply the same membership rule when settling the edited slot. The containing block still needs the aggregate count of child subtrees carrying positioned boxes. That count can stay positive through a change in the direct child's own membership.

## Intrinsic flex rows and a child that stays absolute

ADR-0027 records the Chrome `percent_indefinite` fixture. When a child reads the width of a single-line flex row whose width is still unknown, the row probes its intrinsic width and lays out its children again using that known width. The retained row and flex fallback call `row::items_read_width`. The independent Taffy oracle implements the documented Chrome exception by inspecting its own child styles in `crates/gui/tests/common/oracle.rs` (`reads_width` and `flexbox_counted`).

Round 3 found that both implementations included an absolute child in this decision. The matching cold result hid a shared mistake. CSS Flexbox §4.1 excludes absolutely positioned children from flex layout and defines their static position against the resulting container. Taffy's flex-item collector filters both out-of-flow children and children that generate no box at `references/taffy/src/compute/flexbox.rs:855–856`. Blink's `FlexLayoutAlgorithm` collects positioned children for later placement at `references/chromium/third_party/blink/renderer/core/layout/flex/flex_layout_algorithm.cc:837–843` and skips them in its intrinsic-size loop at lines 3080–3081. [CSS Flexbox §4.1](https://www.w3.org/TR/css-flexbox-1/#abspos-items)

The Chrome exception in ADR-0027 concerns an in-flow paragraph. The dependency scan must use the same flex-item membership criterion as the sizing pass. The child's own percentages still resolve when the containing block places it. Seed 212 can check both contracts against raw Taffy, and pre-edit sibling geometry supplies an independent invariant even if two post-edit implementations repeat the same mistake.
