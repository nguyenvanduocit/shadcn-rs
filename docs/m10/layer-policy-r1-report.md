# LAYER-POLICY round 1

`Div::layer` accepts a fixed Layer or a closure. The declaring region keeps the closure's owner and uses the same tracked evaluator as deferred positioning. Its retained frame entry supplies the new policy to hit testing, dismissal, focus and accessibility. Publishing the stack updates existing handle slots. A panic holds the previous value for the live and cold frames, and a late evaluation drops a disposed owner's registration.

With setup-time sampling, all three initial scenarios failed plain and cold. The dialog stayed non-modal, the accessibility delta lacked a modal node, and the panic in the changed policy never ran. With tracking, four toggles kept the node ID, stack path and focused descendant. Escape resumed when enabled again. The panic surfaced once and a later write recovered. Additional scenarios exercise owner disposal and replacing the programmatic dismiss handle and callback.

ADR-0024 requires the page root to become hidden to assistive technology while a modal is open. The toggle updates the region and any root crossing the modal floor. With 4 and 1,024 page siblings, each toggle placed at most two nodes, read at most two accessibility entries and sent at most two. The 24-seed generator toggles three mounted regions independently and compares their actual access nodes to the signal model. A deliberately untracked read fails the independent cold frame's policy comparison.

The measure command sent to the coordinator was `cargo test -q --release --locked -p gui --test layer_policy classes_8_10_11_four_policy_edits -- --nocapture --test-threads=1`. The scoreboard case is `layer_policy/four-flips`. PORT-overlay owns the dialog caller and probe. The changes are uncommitted for round-one review.

Plain and cold runs passed all five policy scenarios, seven relocation scenarios, 18 accessibility tests and 13 active referee tests. The existing K4GREEN case remains ignored. Targeted Clippy passed with warnings denied. The release scoreboard completed 39 cases with zero regressions and zero failed commands. It recorded zero setups, unmounts and bindings for the four policy flips.

## Round 2

The compositor wheel continued scrolling the page when modality turned on and stayed blocked when modality turned off. Both repros failed plain and cold. A modal mounted initially blocked the wheel correctly. Before changing invalidation, the new cold comparison caught both stale tables on frame two. It checks the blocker position and the node keys marked below-modal in the actual hit and scroll tables. The painter now tracks which shown regions were modal when it recorded those tables and rebuilds them when their membership changes. The seeded policy edits include a page scroller below the three changing regions.

The corrected accessibility budget is one entry for the toggled dialog plus one for each parentless root whose hidden flag changes. With either 4 or 1,024 page siblings, both directions visited and sent exactly two entries with zero earlier deferred roots and exactly ten with eight. The test checks the new modal and hidden flags as well as the counts.

An initial policy panic was already held across a cold rebuild. A plain and cold regression test observed exactly one call and an empty layer stack on the next frame. The lookup now explicitly returns the held optional layer, including an empty result.

The coordinator moved items 2 and 3 to FOCUS-CHAIN round 2 after both focus failures reproduced plain and cold. That task owns retaining the focused fallback on scope release and replacing a mounted scope's explicit return target while preserving its inherited chain.
