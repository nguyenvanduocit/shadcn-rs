# PASS — K8 round 3, Codex verification

No IMPORTANT finding reproduced in the claimed changes since `e6930963`. Sixteen repository tests and two independent review probes passed both plain and with `GUI_COLD_CHECK=1`.

| Claim | Verification |
|---|---|
| Retained node references | `element.rs:2159` uses the ordinary attribute setter, whose fixed and bound branches are shared at `element.rs:1371` (class 26). The repository regression checks `controls`. An independent probe checked both `controls` and `labelled_by` against the actual target ID. Both relations moved from A to B, kept B after the reader panicked, and cleared on the next successful read. The target kept its ID and a separate fixed-value reference resolved throughout. |
| Splitter and resizable | Deferred registration writes the panel entry at `splitter.rs:1006`. The panel reference and handle controls read the same tracked entry. The primitive fixture resolves `controls=Tools` and both styled resizable flows pass. Neither caller overrides the panel reference. |
| Scroll area | The primitive mounts the bar, thumb and corner through its three controls. The styled wrapper supplies boxes. The public-parts scenario checks policy, overflow, corner width growing from 8 to 14 px, and removal of the vertical axis. The direction/axes scenario and thumb movement without rerunning the body also pass. |
| Date and range picker | The shared trigger reports `Some(true)` when open and `Some(false)` after closing. Both availability levels block activation and restoring availability permits reopening. An independent probe changed the locale from English to Vietnamese after mount and checked the AccessKit button name for each picker. |
| Kept drawer | The fixture binds visibility and inertness to the same tracked Kept predicate at `overlays.rs:1389–1405`. The Escape/reopen regression observed the hidden panel, loss of inner focus and return of the original visible node ID. It checks focus and visibility directly. The inert attribute was verified by source inspection. |
| D159 diagnostics and triage | Both interruption tests passed with exact comparisons against the decorated panic. The expected string includes `text_spans`, component `each`, the row binding’s caller file, line and column, and the original panic message. The helper captures the caller separately from the production diagnostic. The randomized-collection order audit also passed. |

Four D158 sweep fixtures retained their original assertions:

- Fresh drawing data binds the frame label to the tick. The test observes both labels and still runs the cold paint check.
- The two clipping cards bind their radii. The test checks live geometry and retains the hit comparison against the previously presented pixels. Its untracked radius read supplies the expected value in the assertion.
- The focused field uses a keyed dynamic view. Both re-keys replace the node and retain the caret and scroll checks.
- The right list binds its width. The test observes 100 and 120 px and still requires the presented text to share its allocation.

The release scoreboard ran the registered table-interaction harness with its append captured in memory. It reported `3 cases, 0 regress, 0 failed commands`. The one-row scroll matched its baseline of 0 setups, 0 unmounts, 3 bindings and 38 key reads. This measures virtual-table scrolling. The primitive thumb scenario measures body reruns; the scoreboard has no separate styled-scrollbar binding count.

The two temporary probes reported `2 passed; 0 failed` in each mode. Their file was deleted.
