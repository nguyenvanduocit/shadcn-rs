# Retaining an out-of-flow placement after an intrinsic edit

The engine owns the placement of a text box after an edit to its contents or to a descendant's style. The seven oracle cases involve an absolutely positioned box. Its containing block can reuse the geometry of intervening in-flow ancestors and still owe the positioned box a new layout.

* Blink's `MarkContainerChainForLayout` jumps from an out-of-flow object to its containing box and marks simplified layout there. This preserves the placement obligation when an intermediate object's geometry remains valid. See `references/chromium/third_party/blink/renderer/core/layout/layout_object.cc:1704-1714`.
* Taffy puts claimed candidates on a worklist, lays them out at the containing block's area, translates surfaced candidates and adds their overflow to that owner's union. See `references/taffy/src/compute/oof.rs:830-888`. A fresh Taffy tree therefore observes the new text or style on every placement.
* Servo passes collected boxes through temporary positioning contexts. The fragment establishing the containing block takes its boxes, lays them out, and processes newly surfaced descendants. See `references/servo/components/layout/positioned.rs:338-368`.

The common rule is to preserve the containing block's work independently of a normal-flow parent's size. CSS Positioned Layout §4 resolves an absolutely positioned box's used dimensions against its containing block. CSS Overflow §2.2 includes the eligible border boxes and visible overflow of boxes owned by that containing block. [Positioned layout](https://www.w3.org/TR/css-position-3/#abspos-layout) · [Scrollable overflow](https://www.w3.org/TR/css-overflow-3/#scrollable).

ADR-0042 adds a workload constraint. Rebuilding a thousand siblings to place one edited label defeats the indexed update. When the engine lacks a complete set of old answers for a positioned box, its existing reposition flag and containing-block slot carry that obligation. The oracle must continue comparing every box's location, size and overflow.
