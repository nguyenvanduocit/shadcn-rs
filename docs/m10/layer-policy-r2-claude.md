# LAYER-POLICY round 2 · Claude verify · PASS

The orchestrator saved this from the reviewer's returned text. The reviewer deleted its check file `crates/gui/tests/qa_layerpolicy_claude.rs`.

Items 1, 4 and 5 are all FIXED. Items 2 and 3 moved to FOCUS-CHAIN round 2 and were not judged here.

## Runs

Each suite ran plain and with `GUI_COLD_CHECK=1`, and all passed:
- `layer_policy`: 9 passed.
- `layout::referee`: 13 passed, 1 ignored. This includes `generator_rejects_an_untracked_policy_read` and the `policy_edits` stream.
- The reviewer's check file: 3 passed. It also forces `check_cold(true)`.

## 1. The compositor follows an in-place modal toggle: FIXED

The wheel cases ran with three toggles each:
- toggled on: the wheel is blocked;
- toggled off: the page scrolls;
- mounted modal: the wheel is blocked;
- no modal: the page scrolls.

**The fix.** `paint.rs` `hit_changed` compares `modal_regions` against `shown_policy`, so a toggle rebuilds the tables.

**Cold coverage.** `scene_differs` now compares the blocker and the below-modal keys in both the hit table and the scroll table, on every cold-checked frame (`app.rs:1159`).

**Broken variant.** The reviewer could not run one, because the review may not edit source. The engineer reports that the comparison caught both stale tables on frame 2 before the fix.

## 4. Accessibility budget: FIXED

The corrected budget is the toggled region plus each parentless root whose hidden state changes. It does not grow with page size.

| Deferred roots | Siblings | Sent | Visited |
|---|---|---|---|
| 8 | 4 | 10 | 10 |
| 8 | 1,024 | 10 | 10 |
| 0 | 4 | 2 | 2 |
| 0 | 1,024 | 2 | 2 |

`class_13_only_region_and_crossed_roots_change` asserts exactly `earlier + 2`.

## 5. NIT, a panic on the first evaluation: FIXED

`patch.rs` now holds `Option<Rc<Layer>>` directly. After the panic, 3 cold settles ran the policy closure exactly once and left an empty layer stack.

Classes probed: 1, 9, 11, 13.
