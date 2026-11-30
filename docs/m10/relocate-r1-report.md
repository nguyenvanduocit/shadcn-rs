# RELOCATE round 1

The layout engine now keeps the same content node when a deferred declaration docks or floats. A docked child contributes its own box and typed slot to its parent. The deferred declaration keeps the placement tracker across either move. Its reads schedule placement on the retained content root. Changing membership updates parent geometry and rebuilds the frame's layer list. Docking removes the region's layer handler and focus scope. Its mounted component, scroll handle and references stay live.

## Red evidence

With the public enum variant present and the original unconditional layer placement still active, all three new integration tests failed. Class 7 saw three nested layers where two belonged. Classes 8 and 10 saw one layer where the docked frame required zero. See `crates/gui/tests/relocate.rs`. The peer contract and source citations are in `docs/research-2026-11-30-relocate.md`.

## Verification

The three relocation scenarios passed plain and with `GUI_COLD_CHECK=1`. Coverage includes a component output under show, each and dynamic view, a hidden declarer, a nested deferred child, sibling geometry, frame scheduling, focus, scroll offset, dismiss registration, AccessKit identity and a relation through a NodeRef. All eight `k4green_identity` tests also passed in both modes, including recovery after a panicking placement and replacement of reference carriers.

The ported component scenario preserved its counter through four flips. Both runs printed `RELOCATE-MEASURE four-flips: setups 0 unmounts 0 bindings 0`. The orchestrator coordinated registration in `tools/measures.txt`.

The structure generator now flips deferred membership. Issue 167 reproduced at seed 18, frame 60, including a control run with the docked wrapper removed. An exiting declarer and a live one shared a path. The cold build lost one opening history because it keyed both by path. Carrying the order by declarer node ID and child segment kept the two histories separate. The 24-seed suite and both deliberately broken referee variants passed. One previously ignored K4GREEN test remains ignored.

Targeted Clippy passed with warnings denied. The final `python3 tools/score.py` exited zero with 2,838 tests after the orchestrator excluded temporary reviewer repros from the scoreboard. Its measure registry includes the four-flip harness. The changes are uncommitted for engine-lane review.

## Round 2

All four new regression tests failed on the round 1 implementation. The two inline nesting cases lost the named panel on frame one. A floating outer declaration containing inline declarations had zero layers instead of one. A last-slot lift and dock each wrote six frame nodes after four siblings and 66 after 64 siblings.

Directly nested declarations now resolve their fixed inline wrappers when constructed or exposed by component expansion. An independently positioned outer layer gets a box to declare its inner layer. The three scenarios check layer count, the panel's actual layer and its stable ID from the initial cold-checked frame through subsequent flips.

The placement pass records the end of each in-flow subtree. A transfer identifies the first frame index displaced by removing or inserting that child. Earlier frame entries stay in place and receive ordinary geometry updates. A last-slot lift and dock each wrote **two frame nodes** with 4, 64 and 1,024 preceding siblings. These counts measure frame writes, not total layout time. The orchestrator registered `flip_preserves_sibling_writes` as the second RELOCATE measure.

Each of 24 generator seeds now also drives 40 signal-only edits across four retained deferred declarations. Seed 18 with an intentionally untracked read failed the cold geometry check on frame two. Two nodes disagreed and the largest shift was eight pixels.

The seven relocation scenarios, 20 component tests, eight placement and reference tests, and 12 active identity referee tests passed plain and with `GUI_COLD_CHECK=1`. The pre-existing K4GREEN test stayed ignored. Targeted Clippy passed with warnings denied.

`python3 tools/score.py --measure` ran 32 cases with zero failed harness commands. The release run recorded two writes on lift, two on dock, and zero setups, unmounts and bindings across four flips. The scoreboard exited one for three tab binding regressions in the shared tree. The orchestrator filed those against S9C, which owns the concurrent tab trigger colour change, and cleared RELOCATE for verification.
