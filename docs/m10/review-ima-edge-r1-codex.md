# IMA-EDGE-A r1 · Independent Codex review

**FAIL.** Three IMPORTANT findings. Two flex paths reuse stale geometry after a height change. A grid can measure a baseline from a different child than the one used for placement.

I reviewed the uncommitted changes over `1014786f` on macOS. Engine paths below are relative to `crates/gui/src/layout/engine/`. I ran only my `edge_` repros in `crates/gui/tests/poc_ima_edge_codex.rs`, then removed that file.

## Runs

```sh
export SHADCN_RS_AGENT=IMA-EDGE RUST_MIN_STACK=33554432
cargo test --locked -p gui --features testing --test poc_ima_edge_codex -- edge_ --nocapture --test-threads=1
GUI_COLD_CHECK=1 cargo test --locked -p gui --features testing --test poc_ima_edge_codex -- edge_ --nocapture --test-threads=1
cargo test --locked -p gui --features testing --release --test poc_ima_edge_codex -- edge_ --nocapture --test-threads=1
GUI_COLD_CHECK=1 cargo test --locked -p gui --features testing --release --test poc_ima_edge_codex -- edge_ --nocapture --test-threads=1
```

Each run exited 101 with **10 passed, 7 failed, 6 filtered out**. The same seven assertions failed in every run. The two broader tests, `edge_limits` and `edge_warm`, each compared 1,152 pairs across 576 row configurations. Each printed `hits=504 wrong=18`. The five focused tests below isolate the causes. All failures used the normal engine.

For the flex cases, start with default `Node<taffy::Style<String>, _>` styles. A word declares `MeasureReads::TEXT`, returns the known width or 28, height 20 and no baseline. In one `question_pass`, ask the row twice via `trace_ask_on` with both axes, inherent sizing, known width 100, open height and definite available width 100. Change only the definite available height from 16 to 68. Compare the second result against a fresh tree at 68 and replay both events through `typed_layout/ima.rs::inspect` with `cold_answer` and descendant placement bits. Repeat after priming at 16 and invalidating only the row. Each focused flex test failed on all four schedules with both fresh and warm children, eight mismatches per test.

## IMPORTANT 1 · Stretch converts an unrecorded limit into a known height

**D441/D446, class 62.** `edge_stretch` measures a wrapping flex row. Its first child is a stretched flex column containing a word with `height: 50%` and aspect ratio 2. Its second child is an ordinary word. `edge_stretch_layout` places the same tree. `edge_content` measures a single-line version with width 28 and `flex-basis: content` on the column.

| Repro | Second result | Fresh at 68 |
| --- | --- | --- |
| `edge_stretch` | Height 20, first baseline 10 | Height 34, first baseline 17 |
| `edge_stretch_layout` | Column 28 × 20, sibling x = 28 | Column 68 × 34, sibling x = 68 |
| `edge_content` | Height 20, first baseline 10 | Height 34, first baseline 17 |

All three printed `second_ran=false merges=1`. In the warm case the column's two horizontal probes, vertical probe and final request were all hits.

`flex.rs:456–487` forwards the limit and relies on `child_totals[3]` to record a row's transfer. `mod.rs:1567–1585` excludes multiline stretch and children with a length width. But `flex.rs:1018–1035` uses the limit as the child's **known** height for stretch even on this wrapping row. The content basis at `flex.rs:1059–1119` also bypasses the styled width. The horizontal contribution changes with that height. The later cross probe at `flex.rs:1928–1933` cannot recover the transfer from the child's available-height bit. `cache.rs:160–181` consequently masks out the changed parent limit.

Track the dependency when a forwarded limit supplies a known dimension used by the contribution. Keep both the wrap and explicit-width content cases in the generator.

## IMPORTANT 2 · A basis probe consumes the available height before the cross probe substitutes a keyword

**D446, class 62.** `edge_keyword` places a single-line row. The first item has stretch alignment and `height: max-content`. Its custom measure declares `MeasureReads::ALL` and returns height 12 and the known width, otherwise the definite available height as width (76 for MaxContent, 7 for MinContent). The second item is a word.

The row stayed 100 × 20 with first baseline 12 in both trees, but **the first item stayed 16 px wide and the sibling stayed at x = 16, against 68 for both fresh**. Output was `second_ran=false merges=1`. In the warm run both horizontal requests hit at `Definite(16)` and returned width 16. The vertical request hit at `MaxContent`.

`flex.rs:106–119,1106–1133` passes the row's definite cross limit to the horizontal basis and minimum probes. `leaf.rs:236–255` reads that limit. `intrinsic.rs:317–361` and `mod.rs:1339–1355` preserve the leaf's reads on misses and hits. But `flex.rs:1180–1189,1330` takes only the main size from each probe. The keyword prevents the stretch shortcut at `flex.rs:93–97`. The later cross request correctly uses an independent keyword at `flex.rs:1869–1877`, so its `source=None` skips propagation at lines 1928–1933. That loses the earlier, real read.

Accumulate each basis and minimum probe's dependency when it returns, including on a hit. Keep the cross probe's keyword substitution local to that probe. A size-only comparison misses this regression.

## IMPORTANT 3 · Grid auto-repeat counts a template-area row as a fixed track

**D445/D446, baseline contributors.** `edge_grid_area` builds a 100 × 40 grid with two 40 px columns, `repeat(auto-fill, 30px)` rows and a two-row, two-column area template with no named areas. Both children start on row line 2 with automatic columns. Child 0 is 10 px tall with baseline 3. Child 1 is 50% tall with baseline 4 and baseline self-alignment. Compare a both-axis measure requesting lines with placement on a fresh tree at the identical known and available size.

| Configuration | Measure and indices asked for a line | Placement |
| --- | --- | --- |
| No area template | `ans=Some(33.0) demands=[0]` | `ans=Some(33.0)` |
| Two-row area template | `ans=Some(34.0) demands=[1]` | `ans=Some(33.0)` |

All four schedules failed. Both placed boxes start at y = 30, with heights 10 and 5. Only one 30 px repeat fits. The area template adds a row sized by the default auto track. Child 1's percentage is cyclic there, so the first occupied row must use child 0's line.

`grid.rs:1940–1947,1983–2015` derives the automatic repetition length from the total explicit row count minus the other declared tracks. That total includes rows added by areas. The dry scan therefore treats row 2 as another fixed 30 px track. `grid.rs:2022–2041,2068–2073` selects child 1 and adds its 4 px line to the row offset. Taffy takes the maximum of template and area counts at `references/taffy/src/compute/grid/mod.rs:326`, expands actual repetitions at `explicit_grid.rs:305–309`, and sizes the remaining area tracks separately at lines 354–362. Its cyclic exclusion and fallback are in `types/grid_item.rs:171–182` and `mod.rs:935–947`.

Use the actual resolved repeat count and classify the remaining area rows with their auto-track sizing. Keep an assertion on both contributor indices and measure versus placement.

## Other checks

- **Propagation and mutations.** `edge_cross` gave zero merges for consuming and non-consuming controls with fresh and cached children. `ForgetLimit` gave one wrong merge. `ForwardIsRead` forced a redundant run for an unread limit. `edge_d441` reported zero normal merges and one each for `ForgetDefiniteness`, `IgnoreMask`, `CorruptMargin` and `CorruptThrough`. `edge_grid_tracks` passed ten controls per schedule covering fixed, intrinsic, fractional, implicit, repeated and spanning tracks, auto-placement and auto margins.
- **K2.** `k2::edge_admission` imported the actual `cache/user.rs` admission code with controlled answer slots and a test comparison for the proposals exercised. It reported eight refusals in each build and mode, correct exact sizes and floors, layout, child, both proposals, call site, escalation and a new run. This isolates admission from private cache storage. `edge_pair` used the engine's real `content_widths` and got one miss for four calls. Built-ins bypass admission. `edge_panic_reentry` caught a measure panic, replaced the callback with one that lays out another tree and recovered fresh geometry. Public dispatch and placement discard remain #1138. I did not verify them end to end.
- **R5 and K3.** `edge_r5` caught all four stationary mutations on both pinned widths and all four schedules. MaxContent totals for blocks 2–6 were [64,80,96,112,128], [336,464,592,720,848], [81,98,115,132,149] and [140,264,512,1008,2000]. `edge_domain` independently enumerated 256 pairs and 674 seeds per width and matched all 228 unique outside pins. Inflating the bottom height of a FlexRow/FlexColumn chain to 33,554,432 changed the observed maximum from 1,300 to 33,555,710 and tripped the pin comparison. The production referee at `typed_layout/depth.rs:359–403,728–845` reads observed values with its own strict threshold and checks the fixed TSV before applying growth. The edit checks retain fresh replay and live versus cold boxes at `typed_layout.rs:4298–4355,7223–7230`. I reviewed the drivers and ran focused probes, without rerunning the full sweep. D442 retires the old count bound.
- **Tracing and budget.** `edge_trace` counted 871 runs, 871 misses and 435 leaf measures with identical traced and idle geometry. Events matched calls at 1,596 sequential and 2,031 parallel. Child attribution survived and the steady pass was empty. `edge_schedule` matched work and boxes across all four schedules after edits. The IMA-EDGE release `layout_bench 5000 measure` gave 140,005 misses and 60,000 leaf measures sequentially and in parallel with 1 and 7 threads. Seven alternating pairs of `GUI_LAYOUT_THREADS=1 /usr/bin/time -l` at `5000 cold1 7` gave median instructions 7,296,227,174 for the saved pre-EDGE binary and 7,268,659,196 for the review binary, **×0.996222**. One-minute load was 4.74 to 4.70 on 10 CPUs.
