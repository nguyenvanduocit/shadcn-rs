# IMA-INTRINSIC r2 verify (Claude): PASS

Reviewer: Claude subagent a590011f537a83abf. The orchestrator saved this file because the reviewer is read-only.

Every check ran plain and with `GUI_COLD_CHECK=1`, using `SHADCN_RS_AGENT=IMA-INTRINSIC`, and only the named tests.

## F1, class 58 flex: FIXED in all three cases

The r1 repro was rebuilt as `crates/gui/tests/repro_ima_intrinsic_claude.rs` (four tests), run, and deleted.

| Case | r1 (ours vs expected) | r2 ours | Expected |
|---|---|---|---|
| (a) Auto cross margin, ratio item in a 100 px row | 100 vs 0 | 0×100 | 0×100 |
| (b) Content-box flex-basis 50px, 10 px side padding, no grow, no shrink | 50 vs 70 | 70×20 | 70×20 |
| (c) Row item with width: min-content | 77 vs 21 | 21×60 | 21×60 |
| (c) Column item with width: max-content | 21 vs 77 | 77×20 | 77 (Chrome is 20 high; Taffy is 60) |

The repro tests passed 4 of 4 plain and 4 of 4 cold. `typed_layout intrinsic_chrome::` passed 19 of 19 plain and 19 of 19 cold.

## F2, the five Taffy-oracle seeded tests: FIXED

Each of these passed plain and cold:
- flex_rows
- flex_columns
- wrapping_flex
- grid_rows
- block_flow

`the_oracle_is_taffy_where_no_exception_applies` also passed plain and cold.

The exception rests on Chrome evidence. The comparison was not loosened:
- `tests/common/oracle.rs` derives shrink-to-fit from fresh Taffy answers at the two width extremes.
- It applies Blink's inflexible-basis rule and cites the Chrome 145 controls in `typed_layout/intrinsic_chrome.html`.
- It does not reference any `gui::` code.

**Observation (class 35 risk, filed as an issue):** the oracle reports "1 trees with no exception equal TaffyTree; 399 with one, 336 of them differ". For the intrinsic rules, the seeded oracle is now a second implementation of the same Blink reading. A sample of the generated trees should be checked against Chrome goldens.

## D437 conformance

- **Flex shares item construction: yes, on the general algorithm.**
  - Layout and the intrinsic query both call one generic `construct_items<A: Asks<S, L>>` (`flex.rs:1308`; layout at :351, intrinsic at :1288).
  - The two `Asks` implementations are `View` and `IntrinsicCx`, statically dispatched.
- **Grid shares track sizing: yes.** `grid::size_tracks` (`grid.rs:1881`) is called by both `grid_answer` and `intrinsic.rs` `grid_widths`.
- **Block calls layout's helpers: yes.** `clears`, `shares_bfc` and `margins` are shared with placement.
- **The phase is a type: yes.** `IntrinsicCx` exposes only `children`, `contribution`, `child` and `pair`. The column-wrap exception is declared.
- **A leaf that reads its height is keyed on that height: yes.** `height_reading_leaf` makes the node `depends_on_block`.
- **The pair store is bounded: yes.** `Store::keep` keeps 16 entries with second-chance trimming, and never evicts an entry from the current pass.
- **The cold pair referee is independent of intrinsic.rs: yes.** `cold_pair` builds a fresh TaffyTree. The engine's built-in cold check still goes through intrinsic.rs, but it serves as a cache check.

## Verdict: PASS
