# A relayout boundary's answer is more than its size (BASELINE-STALE, issue 1033)

Contract: live layout equals a cold rebuild after every edit (ADR-0014, ADR-0027). Owner: the layout engine's
cache and its relayout boundaries (`crates/gui/src/layout/engine/{cache.rs,mod.rs}`).

## The failure and its state transition

L2-COUNTS-C's generator: under a CSS row aligning its items on their baselines, an item lands at a stale baseline
after an edit (seed 2000062 step 22: node `[0, 1]` live y 52, cold 70; seed 2000032 step 11: root overflow bottom
64 vs 63). A fresh build of the pre-edit tree plus the edit is right, so a kept answer outlives its input.

The transition (found by instrumenting `relayout` in `mod.rs`, reverted): a node `C` whose parent `P` asked it only
a final layout at a size `P` fixed is a relayout boundary (`Node::is_boundary`, Flutter's rule). A style edit below
it reaches `C` as `Change::Outer` (`finish_settle`), so `C` is laid out alone with `P`'s question, and nothing goes
up. But `P` read more of `C`'s answer than the size it fixed: `C`'s first baseline. `P`'s own first baseline is
its first child's (typed `typed.rs:1963`, block `block.rs:1522`, flex and grid by Taffy's rules), and the baseline
row above reads `P`'s to place its items. In the four failing runs the boundary's baseline moved 40 -> 55,
45 -> 30, 72 -> 77 and 72 -> 90 while its size stood, and `P`'s answer, built on the old baseline, stood with it.

A node changed inside whose parent did not fix its size takes the other path: its answers are run again and
compared with the old ones (`verify`), and that comparison is of the whole final layout, baselines included. Only
the boundary path skipped the comparison: failure class 26, a second path to one judgement.

## Peers

- **Flutter** has the same boundary rule and the same hole, and closes it conservatively.
  `references/flutter/packages/flutter/lib/src/rendering/box.dart:2845-2856`: "A render object's performLayout
  implementation may depend on the baseline location or the intrinsic dimensions of a descendant, even when there
  are relayout boundaries between them. The `_layoutCacheStorage` being non-empty indicates that the parent
  depended on this RenderBox's baseline location, or intrinsic sizes, and thus may need relayout, regardless of
  relayout boundaries." Baselines are cached per constraints (`box.dart:1139-1160`, `_cachedAlphabeticBaseline`),
  and any node whose baseline was read marks its parent dirty on every change, whether the baseline moved or not.
  Reading a baseline is asserted to happen only from the parent's layout (`box.dart:2477-2500`).
- **Blink** avoids the case by construction: `ObjectIsRelayoutBoundary`
  (`references/chromium/third_party/blink/renderer/core/layout/layout_object.cc:1443`) never makes a flex item
  (`:1521`) or a grid item (`:1529`) a boundary, requires a formatting-context root (`:1488`), and otherwise needs
  layout and size containment (`:1539`, and CSS Contain 2: a box with layout containment has no baseline; ours,
  `block.rs:403`) or fixed sizes with overflow clipped on both axes. Its boundaries rarely hand a baseline to a
  parent that reads it, at the price of far fewer boundaries.
- **Taffy** has no boundaries: `mark_dirty` clears every ancestor's cache up to the root
  (`references/taffy/src/tree/taffy_tree.rs:943-965`), and its final-layout entry keeps the whole `LayoutOutput`,
  baselines included (`references/taffy/src/tree/cache.rs:208, 279`), while a size hit is rebuilt from the size
  alone (`cache.rs:291`, as our `SizeAnswer`, which no parent reads a baseline from). Its flex baseline pass reads
  each item's first baseline from a final layout (`references/taffy/src/compute/flexbox.rs:2132-2172`).

## The rule adopted (round 1; narrowed in round 2, below)

Flutter's observation, with our check rule instead of its blanket one: a relayout boundary laid out alone is judged
as a checked answer is. Its new final layout is compared with the one its parent used (kept past the clear,
`NodeCache::final_answer`) by the one judgement both paths share (round 1 `answers_as_before`, now `cache::moved`:
every field of `LayoutOutput` named, the scrollable overflow aside because that reaches the parent through the
overflow union). When it differs, the change goes up as a failed check's does, and the parent checks its own
answers.

The gap in prior art: Flutter sends every change of a node whose baseline was read to its parent (an edit below a
first child that sets a list's baseline would check the list each time), and Blink gives up boundaries for flex
and grid items. Ours keeps the boundary and goes up only when the answer the parent read changed, so an edit that
moves no baseline costs what it cost before (`a_boundary_whose_baseline_moves_moves_what_aligns_on_it` compares
the misses with the old rule's), and the edit counts of `layout_bench 5000` and every `LAYOUT-MEASURE` case are
unchanged.

Known edge cases: a kept answer for another question (none is found, so the change goes up: conservative); a
boundary with an out-of-flow box inside already never lays out alone (`subtree_has_positioned`); a block in its
parent's formatting context is never a boundary (its margins, ADR-0014 "Faults tests/block.rs found").

## Round 2: go up only as far as the parent read (review r1, F1 and F2)

Review r1 measured the r1 rule (the whole answer, found by its exact input) sending changes up that no parent
read: after a resize the kept answer was not found (`(2, 1)` -> `(1002, 2)` calls and misses over 1,000 fixed
siblings), a last-baseline move went up though no container reads a child's last baseline (`(1003, 2)`), and a
middle row's first-baseline move reran a 1,000-row list whose own baseline is its first row's (1,004 calls vs 3).

What is adopted, with Flutter's distinction kept and made exact:

- **The answer is found as a hit finds it.** `NodeCache::final_answer` matches by `Key::answers_final`, the one
  "same question" judgement `get`, `has` and `is_free` now share (class 26), so a question the parent asked again
  in a form the entry answers (a parent size it reads nothing of) finds it. A truly missing answer still goes up.
- **What moved is graded** (`cache::moved`): nothing, the last baseline, the first baseline, or the answer (size,
  margins, out-of-flow boxes). A check of a node's answers (`verify`) still counts any difference.
- **Each container records whose first baselines it read** (`BaselineRead` on the node, as `ParentUse` records
  what it used of a child's size), reset to every child at each final layout and narrowed by the algorithm that
  knows: Taffy's flexbox rule takes one item's (CSS Flexbox 1 §8.5, `flex.rs`, `row.rs`, `stack.rs`; Taffy
  `flexbox.rs` "8.5. Flex Container Baselines"), the grid's fast path its first item's (CSS Grid 2 §11.8), a typed
  container the first child with one and the children before it (`typed.rs`). A block, an inline formatting
  context and Taffy's fallback grid keep "every child" (their children are rarely or never boundaries: a block's
  carry collapsible margins, an inline's are never fixed). No container reads a child's last baseline: each builds
  its own from a first (`Baselines::from_first`), so a last-only move never goes up.
- **A boundary laid out alone** sends its change up when its answer moved, and when only its first baseline moved
  sets a flag its parent reads after the job: the parent's results are stale only if it read that child's.

Flutter (`box.dart:2845-2856`) treats any cached baseline as read; this records which one was. Blink avoids the
question by having no flex or grid item boundaries (`layout_object.cc:1521, 1529`). Where nothing read moved, an
edit now costs what the rule before issue 1033 cost (`a_boundary_change_goes_up_only_as_far_as_its_parent_read_it`:
`(2, 1)`, `(2, 1)`, `(3, 2)` at n 100 and 1000), and the r1 rule is caught by each of those cases.
