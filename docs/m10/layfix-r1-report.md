# LAYFIX round 1 — issue 143

Renaming a retained option and group heading now preserves the option identity and paints the new labels. The K6 scenario failed in `Node::is_boundary` before the change and passed afterwards, both plain and with `GUI_COLD_CHECK=1`.

## State transition

A parent cache clear set every child's `tight` to true. Its old final input survived because a previously scheduled boundary job can still need that question. During layer placement, `compute_root` drains pending work bottom-up before the parent asks its children again. A changed descendant's answer can make its row stale when the row has already dropped its own cache. The no-check branch of `relayout` then combined the newly reset flag with the previous loose final input and classified the row as a boundary.

The layout engine now starts a new parent-cache lifetime with the child's usage unasked. An actual fixed final question establishes the boundary. Any other use disqualifies it until the next cache clear. Ordinary and memoized placements record their usage at the same sites as before. The last input remains available for jobs already scheduled. The typed assertion is unchanged. See [peer research](../research-2026-11-30-layfix.md).

## Regression coverage

| Failure class | Evidence |
| --- | --- |
| 7, nested layer | `a_retained_layer_remeasures_its_hug_row_after_a_label_edit` edits bound text and padding in a retained layer. It hit the original assertion before the change and passed after it. The row widens and the frame matches a cold build. |
| 9, condition introduced by an edit | The typed layout generator now chooses a nested text leaf and changes its content and both enclosing containers before the next layout. Every edit is compared with freshly built geometry across four schedules. |
| 11, referee independence | Fresh trees reconstruct the layout from the description. The existing deliberately displaced model test still detects the wrong result. |

The change introduces no callback, lifetime or scheduling changes (classes 1–4, 10, 12, 15–19, 22–24), value or setter rules (5–6), identity changes (8), growing storage or scans (13), linting (14), or incident detection and retention (20–21).

The deterministic scoreboard ran eight measure cases with zero regressions and zero failed commands.

All 19 layout engine unit tests passed. The 54 typed layout tests, 14 typed element tests and 12 layer tests passed plain and cold. The generator used 300 seeds, 24 steps and four schedules. The workspace build, touched-crate Clippy, dependency bans and score ratchets passed on the final `tools/check.sh` run. Its only failures were formatting in S9B's `crates/gui/src/styled.rs` and `crates/gui/tests/decoration.rs`. The round is uncommitted and ready for review.
