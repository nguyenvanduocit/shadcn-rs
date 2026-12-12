# RATIO r2 · Codex verification

All five r1 findings are **FIXED** under [§9.1, D433 and D434](../research-2026-12-12-layout-bridge-root.md#91-the-ratio-contract-refined-after-ratio-r1-2026-12-13-d433-the-rules-d434-enforcement-and-taffy-paths-issue-1121-grid-ratio-supersedes-9s-function-sketch-where-they-differ). The separate general-grid rows assigned to GRID-RATIO #1121 are **CHANGED**.

I reran the [r1 report's two Rust repros](review-ratio-r1-codex.md#reproduction) unchanged on macOS, including all 12 geometry cases and the ownership probe. I rendered those 12 cases again in Chrome 145. Plain and cold runs agreed. Sizes below are in logical px. Engine paths are relative to `crates/gui/src/layout/engine/`.

| r1 finding | Verdict | Verification in both modes |
| --- | --- | --- |
| 1 · Transferred limits | FIXED | `absolute` 60 × 75, `reverse` 120 × 30, `inner_row` 60 × 60, `line` parent and item both 75 high, `wrap` first child 15, `column` 400 × 20. L1–L4 preserve the content floor and explicit flex stretch. See `ratio.rs:117–155,459` and `flex.rs:794,1114,2402–2414`. |
| 2 · Percentage limits | FIXED | `grid_pct` 80 × 40 and `inset_pct` 40 × 20. Both are active cases in `ratio_cases.html:9–10`. L6 uses the positioning area in `ratio.rs:537–556`. The general grid resolves its own area through D434's exception at `mod.rs:3418–3420`. |
| 3 · Percentage basis | FIXED | First child heights are 15 in `pct` and 0 in `fit`. L4, L5 and L7 preserve the initial basis when the item height is unresolved or measured. See `flex.rs:2402–2414` and `ratio.rs:212–222,360–390`. |
| 4 · Auto-width roots | FIXED | `root_flex` 60 × 75 with first child 15 and `root_grid` 60 × 60 with first child 0. Both use the viewport stretch at `mod.rs:3026` and `ratio.rs:279–317`. |
| 5 · Alias and inverse transfer | FIXED | The actual scan exited 1 for both the direct read and the original method reference followed by `60. * ar.recip()`. The aliased read on the ordinary engine view returned `None`. Both compile-fail checks passed. |

## D434 ownership and grid scope

`Ratio(f32)` has a private field, no scalar getter, no `Deref` and no scalar conversion trait. Its construction doctest passed. The two negative doctests rejected field access and scalar multiplication (`ratio.rs:16–33`). Natural image sizes use `Ratio::natural` in `layout/leaf.rs:214`. The single `aspect_ratio` token scan at `tools/check.sh:196–214` passed on the real layout tree and rejected the injected snippets. The r1 raw Taffy example still computes 30 outside the engine. Inside the engine, the scan rejects that source and the ordinary style view hides the scalar (`ratio.rs:618–624,791–798`).

**CHANGED · GRID-RATIO #1121.** Only the general-grid item adapter exposes the ratio to Taffy. The separate 219-row fixture is held by one named ignored test, `grid_ratio_1121_general_grid_item_sizing` at `crates/gui/tests/chrome_layout.rs:1091–1098`. Explicit execution failed on 80 rows and 165 rectangles in each mode, including the implicit `grid-block-autopct` at 60 × 30 versus Chrome 60 × 75. D434 assigns those differences to #1121. All 12 original Codex cases remain active, including `grid_pct` and `root_grid`.

## Runs

I ran these commands with `SHADCN_RS_AGENT=RATIO` first with `GUI_COLD_CHECK` unset and again with `GUI_COLD_CHECK=1`. The two r1 repros, four filtered Chrome tests, style-view test and three Ratio doctests passed in each mode. All three Chrome recaptures matched byte for byte. The explicitly requested ignored test produced the differences above. Forge reported its LLVM fallback for gui.

```sh
cargo test --locked -q -p gui --test poc_ratio_r1_codex -- --nocapture --test-threads=1
cargo test --locked -q -p gui --test chrome_layout class58_ -- --test-threads=1
cargo test --locked -q -p gui --lib class58_only_the_general_grid_adapter_exposes_a_scalar
cargo test --locked -p gui --doc -- Ratio
cargo test --locked -q -p gui --test chrome_layout grid_ratio_1121 -- --ignored
for f in ratio_cases grid_ratio ratio_matrix; do
  node crates/shadcn/verdict/layout.mjs engine/$f --stdout | cmp - crates/gui/tests/chrome_layout/engine/$f.chrome
done
```

I removed the temporary repro after verification. No implementation or permanent test files were edited.

PASS
