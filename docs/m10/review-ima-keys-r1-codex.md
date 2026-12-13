# IMA-KEYS r1 · Independent Codex review

**FAIL.** The retained tree can disagree with a fresh layout after an ordinary parent style change. Five IMPORTANT findings follow. D440 withdraws the old per-node bound and per-axis clause. I excluded those counts, #1127 and #1133 from this verdict.

I reviewed the uncommitted handoff paths on macOS. Engine paths below are relative to `crates/gui/src/layout/engine/`. I ran my own `crates/gui/tests/poc_ima_keys_codex.rs` plain and with `GUI_COLD_CHECK=1`, then removed it. Both runs had the same 10 failing probes and 7 passing controls. The failure names below identify the individual assertions.

```sh
SHADCN_RS_AGENT=IMA-KEYS cargo test --locked -p gui --features testing --test poc_ima_keys_codex -- --nocapture --test-threads=1
```

The repros use `Node<taffy::Style<String>, _>` with default styles except as stated. The word leaf declares `MeasureReads::TEXT`, returns the known width or 28 and height 20, and has no baselines. The custom leaf keeps the default `MeasureReads::ALL`, returns width 20 and uses the definite available height, 10 for MinContent or 40 for MaxContent. The two retained tests use `compute_root` at width 80 and MaxContent height, edit only the root, call `settle(true, false, Change::None)`, then compare the next layout with a newly built tree.

## IMPORTANT 1 · Flex loses block definiteness in both measurement and placement

**Systemic, K1/K2, classes 35 and 62.** `mod.rs:1610–1618,1882` derives the flag solely from descendants' parent-height declarations. `cache.rs:222–237` then drops the bit unless that flag is set. Two independent consumers disprove that condition.

- **Percentage basis.** In `retained_root`, an 80 px wide auto-height flex column contains another column and a word with 50% flex basis and zero minimum height. Set the outer height to 20. The inner placement stays 80 × 20 and only `known_dimensions_are_definite.height` changes from false to true. The inner node hits. The word remains **20 px high against 10 px fresh**. In `basis` and `basis_layout`, ask the inner column directly at 80 × 100, first indefinite then definite. The second B and placement both give first baseline **20 against 50**. The basis is resolved by the container in `stack.rs:506–518` and `flex.rs:1022–1033`. It is absent from `mod.rs:3641–3667` because the item itself does not resolve it.
- **Wrapping without percentages.** In `wrap_layout`, place a wrapping flex column of two words at 80 × 30, changing only that same bit. The cached second word stays at **(0, 20) with width 80**. Fresh it is at **(40, 0) with width 40**. `flex.rs:727–731,1384–1391` uses definiteness to decide whether to form lines at all.

No undeclared-read fault fired. `reads.rs:29–68,105–139` inspects style fields and child records, missing both decisions in the parent. Record the actual use of definiteness and propagate it through the relevant algorithms. Adding only a percentage flag for flex basis would still miss wrapping. Exercise both transitions in the generator, including retained edits at unchanged numeric dimensions.

## IMPORTANT 2 · An inline child reads available height even at a known paragraph height

**Systemic, K1/K2, class 62.** In `retained_inline`, an 80 × 60 flex column contains a 50 px high custom leaf with one custom inline child. Increase the root height to 90. The inline parent remains 80 × 50. It hits and leaves the child **60 px high against 90 px fresh**. In `inline_limit`, directly place the same paragraph at 80 × 50 with available heights 10 then 40. The child stays at 10 against 40 from `cold_answer`.

`stack.rs:641–662` supplies the available size separately. `inline.rs:87–96,263–272,301–313` forwards the raw available height for final child placement. `cache.rs:44–50,222–226` retains only the known height on that axis, even when the inline algorithm declares the limit. `reads.rs:66–68` returns before recording it. Both callbacks declared every read. Make the value forwarded to the child agree with the placement identity and check it at consumption. Cover this with a fixed paragraph inside a resizing parent.

## IMPORTANT 3 · D397 reports a repeat for distinct margin modes

**Systemic, K1, classes 11 and 62.** `margin_cells` asks a block with one block word whose top margin is 10 for B at 80 × 100 twice in one `question_pass`. Change only `vertical_margins_are_collapsible.start` from false to true. The answers have top margins 0 and 10, equal sizes and no lines. `Question::same_measure` correctly returns false. `passes().repeated()` returns true and `fault(Bound::RegionRoot, true)` reports `B(=80 x =100) -> 100 ran 2x`.

`cache.rs:243–260` packs all three mode bits. `BudgetQuestion::from_projection` at `cache.rs:621–647` takes only `p.sizing_mode`, so `record_projection` combines the runs and `repeated` at lines 903–910 calls them a duplicate. Keep the full projected identity in the live cells. This is D397/D430 identity, independent of the withdrawn bound.

## IMPORTANT 4 · R3 accepts an incorrect B margin

**Systemic, class 11.** `margin_oracle` uses the same two real block answers. I verified the observed answers differ, then simulated a bad hit by setting the second event's `ran` to false and replacing its answer and source with the first event's. I left its raw request intact. The actual `typed_layout/ima.rs::inspect` with a fresh uncached block per request returned **0 merges, expected 1**. This is a referee mutation. The live store correctly distinguished these two requests.

`trace.rs:39–46,262–273` records only resolved margins and collapse-through. `crates/gui/tests/typed_layout/ima.rs:123–149` compares neither field. D416 and D430 include them in the answer. Compare both components of each collapsible margin set and the through bit for B, and add a mutation at the store that corrupts only those fields. Equal resolved totals alone can collapse differently with a later margin.

## IMPORTANT 5 · A matching placement no longer answers an exact B request

**Long-term, K1, D418.** In `after_layout`, place a fresh word at known 80 × 50, then change only `run_mode` to ComputeSize in the same pass. Both requests ran. The trace showed `[Known, Known]` followed by `[Known, MaxContent]`. D418 requires the second request to hit.

`mod.rs:1474–1489,2812–2819` changes the measure to a natural question before lookup. `cache.rs:195–206,221–226,1373–1381` drops the exact height for an eligible B but retains it for placement. The equality lookup misses the existing placement. The unit control at `cache.rs:1570–1585` uses conservative reads that disable this case. Preserve reuse at the identical exact proposal without treating an imposed height as the natural height for an open request.

## Efficiency observation

**Minor, class 62.** `unused_block` puts a custom leaf under an ordinary auto-height block in a single-line flex column. Ask vertical ContentSize at width 80 under MinContent then MaxContent. The column runs twice and gives 40 twice. The block runs once and the leaf sees only MaxContent. `mod.rs:1672–1676,1883–1888` propagates the custom flag through the block even though `reads.rs:90–100` cuts off this dependency. The flag should follow forwarding. I treated this equal split as efficiency evidence under R3.

## Controls and verification

- **K2 and class 62.** Ordinary columns at 66 and 6 px each ran once and hit once. The direct custom child produced [40, 10, 40]. The two Taffy `flex_percent_child_of_{definite,indefinite}_basis_item` border-box LTR controls under `references/taffy/tests/xml/flex/` gave descendant heights 200 and 0. The checked-in Chrome 145 `columnBasis` expectations matched at growth 0 and 1 under both keywords and definite space. I used the recorded Chrome control.
- **K3 and class 13.** In 1,000 consecutive passes I asked 20 new widths twice each. Exactly 20 ran per pass. Re-asking the last 20 in the next pass hit 16. This verifies retained entries. Vector capacity can retain the peak allocation after truncation.
- **K4 and class 58.** `row.rs:881` and `flex.rs:1580` call `flex_item.rs:124`. My stale-row control swapped preferred width and basis between 20 and 60 with both factors 2. Under both inline keywords the normal path returned the preferred width and the mutation returned the basis.
- **Classes 11 and 35.** My probes through the actual `ima::inspect` detected one split for KeyHeight, one unequal merge each for DropAvailableHeight and DropLineHeight, and one repeat for Evict. UndeclaredHeight faulted at `reads.rs:115`. That mutation forces the boundary read. It does not exercise the missed consumption sites above.
- **Independence.** `trace.rs:405–445` bypasses the answer store for R3. Chain replay compares bitwise raw proposals. Both live and fresh execution still use `algorithm_input`, so agreement alone cannot validate normalization. The general edit report at `crates/gui/tests/typed_layout.rs:4303–4319` inspects a newly built tree for each state. It does not inspect the retained tree's actual hits. The separate cold box comparison can catch stale placement if the generator produces the edit. I ran focused repros only.

**R5.** Rebuilt all three chains with a constant 28 × 20 word, a 400 px viewport and depths 8, 16, 32, 64. All four schedules agreed in both modes. Both growth slopes from `ima::complexity` were zero in each row.

| Chain | Questions by depth |
| --- | --- |
| #1085 CSS-first ratio | 151, 311, 631, 1,271 |
| #1085 typed-first column / row / column | 172, 364, 748, 1,516 |
| #1110 typed-first fr grid / row / column | 198, 422, 870, 1,766 |

**Benchmark.** I used the existing `layout_bench-ima-keys-before` and `layout_bench` binaries in the IMA-KEYS release examples directory. `5000 measure` gave **145,005 misses and 60,000 leaf measures** sequentially and in parallel with both 1- and 7-thread pools. Seven interleaved `GUI_LAYOUT_THREADS=1 /usr/bin/time -l` pairs at `5000 cold1 7` gave median retired instructions 7,275,346,989 before and 7,230,346,385 after, **×0.993815**. One-minute load was 5.02–5.11 on 10 CPUs.
