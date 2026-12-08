# Handoff: GUI-INTRINSIC

This is an engine-lane task with a cap of 3 rounds. It covers issues 311, 397, 711, 712 and 716. To read them all,
run `python3 .claude/guard/guard.py issues GUI-INTRINSIC`.

## Canonical design

The design is **D261**, described in docs/m10/design-2026-12-09-intrinsic.md. That note is the contract: the two
rules (`Text::width_rounds_up`, `Div::width_ignores_content`), the files, the failure cases, the referees and the
scenarios.

The shadcn callers are in scope: NativeSelect option labels set `width_rounds_up`, and CardHeader sets
`width_ignores_content`. Both are covered by the verdict.

## Process

1. Write a research note at `docs/research-2026-12-09-intrinsic.md`. Reuse the design note's citations.
2. Write red tests first, one for each failure case the note lists:
   - an intrinsic-width shortcut that bypasses `Node::asked`;
   - only one of the two text measure paths rounding;
   - a stale cache after a flag toggle;
   - a block or `fill` child that arrives with no width;
   - composition order with `asked_typed`.
3. Build the referees, each with a broken variant it catches:
   - the seeded round-up check, with one broken variant per measure path;
   - the "emptied twin" check for the header rule.
4. Add a mark bit to the seeded layout generator.
5. Run verdict on these pages, in all styles: native-select, input-otp, message-scroller and card. Target: InputOTPForm
   352 px, MessageScrollerAnimation 325.2 px in Mira, and the Invalid native select at 99 or above in every style.
   Nothing else may drop below its floor.
6. Use `SHADCN_RS_AGENT=GUI-INTRINSIC` for every cargo command. Run only filtered tests, both plain and with
   `GUI_COLD_CHECK=1`, then `tools/check.sh <paths>`.
7. Append an "r1 engineering report" to this file. Do not commit.

## r1 engineering report

D261 is implemented. NativeSelect rounds the intrinsic shaped widths of its option labels in both
text measure paths. CardHeader answers intrinsic width as an empty box through `Node::asked` and
lays out its children at the width supplied by its parent. The atomic-inline path now normalizes
its query before the cache lookup. A contained width supplied by layout cannot establish a
parent-fixed relayout boundary, and the text measure cache distinguishes an exact width from
the same available width for rounded leaves.

The pre-change run reproduced the missing ceiling, a missing change to an ancestor's width after
a toggle, and missing width before typed limits. The seeded text referee rejects an unrounded
result from either measure path. The emptied-twin referee rejects the full unmarked control and checks min- and
max-content widths at every participating ancestor in both layout generator schedules. The
focused tests cover block stretch, typed fill, atomic inlines, the leaf pair shortcut, ratio
transfer, hidden boxes, cache invalidation and the actual docs specimens.

The pinned light verdict ran `native-select`, `input-otp`, `message-scroller` and `card` in all
eight styles. The left values are the pre-D261 `VERDICT-FORMS` reports.

| Style | NativeSelect Invalid | InputOTPForm | MessageScrollerAnimation |
| --- | ---: | ---: | ---: |
| Vega | 95.9 → 100.0 | 0.0 → 98.2 | 99.6 → 99.6 |
| Nova | 97.0 → 100.0 | 0.0 → 98.1 | 17.2 → 100.0 |
| Maia | 98.1 → 100.0 | 0.0 → 98.1 | 99.5 → 99.5 |
| Lyra | 90.7 → 100.0 | 0.0 → 98.3 | 0.0 → 100.0 |
| Mira | 96.5 → 100.0 | 0.0 → 98.1 | 0.0 → 99.9 |
| Luma | 99.4 → 100.0 | 0.0 → 98.8 | 99.6 → 99.6 |
| Rhea | 99.4 → 100.0 | 0.0 → 98.8 | 99.6 → 99.6 |
| Sera | 99.6 → 100.0 | 0.0 → 98.4 | 99.2 → 99.2 |

Mira's verdict matches painted widths of 354 px for InputOTPForm and 327 px for
MessageScrollerAnimation, including their rings. The scenarios check 352 px and 325.2 px in
layout. Nova's Animation specimen scored 100 with a painted width of 374 px against the
reference's 373 px, within the verdict's one-pixel tolerance. The NativeSelect scenario checks
the current unringed Vega and Lyra widths of 114 px and 104 px. The pinned verdict's painted
widths are 120 px and 106 px respectively.

No compared score decreased relative to the pre-D261 runs. The two committed floor misses
reproduced with byte-identical native images from before D261. Vega PreviousContext scores
64.4 against 69.5 (#464), and Sera OpeningPosition scores 68.7 against 69.5 (#715). The verdict
artifacts are under `$(SHADCN_RS_AGENT=GUI-INTRINSIC tools/bin/target-dir)/shadcn-verdict`.

The two builders and the `Leaf::Text` field were updated by hand in the API snapshot. The
reciprocal lint issue #717 was closed after reusing the engine's rectangle addition helper.
The authorized follow-up in the list test uses checked subtraction to compute its fixture
range. The 12 filtered GUI tests and four shadcn component and docs scenarios passed both
plain and with `GUI_COLD_CHECK=1`.

The scoped `tools/check.sh` passed motion, public API, doctests, workspace compilation,
formatting and scoreboard ratchets. Its strict Clippy step hit the in-progress FRAME-SLOT
prototype (#719). Strict all-target Clippy passed for both gui and shadcn after the FRAME-SLOT
owner test-gated the prototype and exercised its accessors. No commit was made.

## r2 engineering report

Both review reproductions failed before the fix, plain and with `GUI_COLD_CHECK=1`.
The definite-height box was 120 px wide, and the atomic inline with equal min/max heights
was 0 px wide. Both now measure 40 px.

`Node::asked` resolves the contained width before looking in the cache. It removes the
child contribution, resolves a preferred width or a width transferred from a definite height,
and applies transferred height limits before explicit width limits. The same helper also
keeps a known-height transfer in `ContentSize` queries, where the parent owns the style constraints.

Both layout generator schedules now compare marked and emptied atomic inlines with the same
ratio declarations, cycling through definite height, equal min/max heights and auto height.
The body comes from the generated tree. The inline wrapper leaves height unassigned,
so the two twins receive the same inputs. A flex column can legitimately assign different
heights after the children are removed.

The width-only atomic inline now checks 14 px of padding plus border with a 90 px child.
The design note records the scenario's unringed widths of 94, 114 and 104 px in Mira,
Vega and Lyra. Those correspond to 98, 120 and 106 px in the pinned r1 Chrome verdict,
with the rings included.

All 13 filtered GUI tests and four shadcn scenarios passed plain and with
`GUI_COLD_CHECK=1`. Scoped `tools/check.sh` passed after the FRAME-SLOT owner fixed
concurrent compile errors in `layout/write.rs` and `layout/place.rs`. No commit was made.
