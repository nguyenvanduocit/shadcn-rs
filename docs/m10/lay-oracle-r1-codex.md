# LAY-ORACLE round 1 — Codex review

**PASS.** All seven regressions reproduce against the pre-fix engine and pass with the placement fix. The debug cold tree meets issue 235's 120-level workload. The separate 1,000-level probe still overflows.

## Placement and invalidation

The five current oracle targets passed all 21 tests plain and all 21 with `GUI_COLD_CHECK=1`.

`1b473264` changed the verification rule from escalating whenever a subtree contains an out-of-flow box to escalating on an explicit reposition request. When a positioned box lost an old answer, `NodeCache::take_check` returned `None` (`engine/cache.rs:782`). The fallback invalidated the box and returned `Outer`. An intervening flow parent could verify equal and stop propagation. The assignment at `engine/mod.rs:1391` preserves the containing block's obligation across that stop. A complete cache still takes the verification path at line 1374. The indexed parent queues a changed child at line 1299, and the placement pass collects its owning slot at line 1715. This accounts for both baseline-enabled runs and the wrapping case.

I compiled the current regression tests against the pre-task debug library `libgui-2744576e3e830daf.rlib`. All seven failed at the seed and step in the brief. The new generator also failed at seed 0 after the positioned text edit: the retained box was 63 × 60 at (101, 100.25), while Taffy produced 21 × 40 at (122, 110.25). The current diff preserves the exact location, size and overflow comparisons. The generator rebuilds Taffy from the description for each comparison (`tests/flex_wrap.rs:482`). That fresh Taffy tree is its cold reference. Running this low-level test with the environment flag does not add a second, fresh GUI layout.

I also exercised the production `settle_child` path with a static wrapper, a right-inset absolute leaf, containing widths of 100 and 48, and intrinsic widths of 20, 90 and 10. Under Clip/Visible, Hidden/Visible and Scroll/Visible, the retained root, wrapper and leaf matched all fields of a fresh GUI layout after each step, plain and cold. This probes layout caching, out-of-flow placement and indexed discovery (classes 7, 9, 11 and 13).

## Stack, order and identity

The debug stress executable reserves 8,512 bytes in `patch_children`, 2,560 in `patch` and 976 in `hold_layers`, excluding saved registers, verified from the ARM64 function prologues. The recursion remains at `layout/patch.rs:367` and `layout/patch.rs:1775`. The cold stress command in issue 235 completed with `all scenes PASS`.

I parameterized the 120-level regression's chain on an 8 MiB thread stack. In this unoptimized arm64 build, **553 nested wrappers passed and 554 aborted**, verified plain and cold. At 554 the crash report shows cache storage under recursive block layout. At 1,000 it shows recursive child patching. Both 1,000-level runs exited 134 with `fatal runtime error: stack overflow, aborting`. The observed boundary applies to this fixture, stack and build.

The layout identity referee passed 14 tests plain and 14 cold, with the same pre-existing ignored case. These cover keyed reorder, nested hidden layers, hide/show, an exit under a hidden parent and identity after an interrupted pass (classes 1, 7, 8 and 10).

## Counters

I compared the 18:32 and 20:22 rows in `docs/m10/measures.tsv` by layout case and counter name. All 117 keys and values matched. The engineer recorded 60 completed cases, zero regressions and zero failed commands for the full 20:22 run. I verified the recorded layout data and kept the review runs scoped to layout.

The temporary integration test `crates/gui/tests/poc_lay_oracle_codex.rs` was deleted.
