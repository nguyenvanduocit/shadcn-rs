# RATIO r2 Claude verify

**Verdict: PASS.** All 9 r1 Chrome cases now match Chrome, plain and cold, and `check_passes` reports no fault.
#1119 and #1120 are fixed, and the generator now has ratio edits.

Command: `SHADCN_RS_AGENT=RATIO cargo test -p gui --test repro_ratio_claude`, run plain and with `GUI_COLD_CHECK=1`.

| Case | r1 engine | r2 engine | Chrome |
|---|---|---|---|
| column_start_box | 100x10 | 100x50 | 100x50 |
| grid_start_box | 100x10 | 100x50 | 100x50 |
| absolute_box | 100x10 | 100x50 | 100x50 |
| absolute_flex_box | 100x10 | 100x50 | 100x50 |
| grid_start_text_box | 84.48x24 | 84.48x42.24 | 84.5x42.25 |
| column_start_text_leaf | 48x24 | 84.48x42.24 | 84.5x42.25 |
| grid_pct_max | 400x20 | 40x20 | 40x20 |
| absolute_pct_max | 400x20 | 40x20 | 40x20 |
| absolute_pct_min | 0x30 | 60x30 | 60x30 |

## #1121 ignored test

The #1121 exception is one named ignored test, `grid_ratio_1121_general_grid_item_sizing`
(`chrome_layout.rs:1092-1093`).

## #1119: FIXED

The stretch case now gives 100x20, as Chrome does, plain and cold.

## #1120: FIXED

- **Token scan:** it flags `aspect_ratio` anywhere under `layout/` outside `ratio.rs`. It catches all the r1 bypass
  forms: a method path, a field map, a `use ... as` alias, and a call.
- **Type:** `Ratio(f32)` has a private field and no `Mul`. The doctests reject reading `r.0` (compile_fail E0616) and
  `10_f32 * r` (compile_fail E0277).
- **Image natural ratio:** it goes through `Ratio::natural` (`layout/leaf.rs:214`).

## Generator

- `RATIO_EDITS = 5_000_000` (`typed_layout.rs:4021`; edits at `:4342-4354`). The edits vary:
  - the parent and item contexts;
  - the ratio (None, 2 or 4);
  - min-height:0;
  - px max limits;
  - percentage max-height.
- `class58_generator_ratio_edits` (8 seeds x 64 edits x 4 schedules) passes plain and cold.
- **Limit:** the tree shape is fixed, and the generator makes no percentage min. This does not block the round.

## NIT

`Ratio::width` and `Ratio::height` are `pub(crate)`, so `r.width(1.0)` would recover the raw ratio. That needs
deliberate misuse, so it is outside the threat model.

**PASS**
