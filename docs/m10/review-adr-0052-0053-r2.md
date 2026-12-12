# Review r2 of ADR-0052 and ADR-0053 (verify only), 2026-12-12

Kept reviewers re-checked their own r1 findings against the revised ADRs (r1 → r2 sections at the end of each ADR). No new hunting (review skill §2b).

## Codex (gpt-6.2-astra) — FAIL on one item

FIXED: 1044 (its r1 scenario: axis and percentage basis), 1045, 1046, 1047, 1048, 1049, 1050, 1051, 1053, 1054, 1055, 1056, 1057, 1058, 1059 (P4, N1, N2).

CHANGED: **1052.** The revised filter gives the correct white weight 1/8 for `t = x + y` with a hard stop at 1.5, but the same fixture must also pass "against a 16×16 supersampled oracle: within 2 code values" (ADR-0053:332, :706). Of the 256 regular subpixel centres, 28 lie above the stop and 8 exactly on it; assigning equality to either colour gives 28/256 or 36/256, both 3.98 eight-bit code values from 1/8. Use the analytic 1/8 as this fixture's acceptance value, or specify area treatment for samples on the discontinuity.

## Claude (Opus) — FAIL on one item

FIXED: I2 (1047), I3 (1055), I4 (1064), I5 (1065), I6 (1049), I7 (1066), I8 (1067), I9 (1059); plausibles 1068, 1050, 1069, 1051, 1070, 1072, 1073; nits 1074.

CHANGED: **I1 (1044), narrowed but open.** `Question` (0052:110-123), `ChildBox` (0052:155-158) and the sealed `CssCx` (0052:269-272) close most of it. Two cited cases are not routed:
- A stretched `free_cross` child is resized with no second layout: `if open_line && c.stretch && c.laid && c.free_cross { c.cross = target(c); }` (typed.rs:1621-1622). `Cx` exposes `cross_free` but no operation that sets a child's box size; placement calls take only a position or `Placement { turn, scale }` (0052:177-183, 352), and a second `Ask::Layout` "is not run … and the parent is faulted" (0052:235-236). So `Row` through `Cx` either changes its counts or faults.
- The list pivot `list_origin` is named as a required input (0052:55) but `OwnBox` carries only `frame()`'s reads (0052:306) and no `Cx` method carries it (0052:149-183).
- So "P0's identity gate now holds by construction" (0052:303-306, 728) does not yet hold.

Partly: **1071.** ADR-0053 refits hit spaces per scroll group and gates "1 group and 0 rows per frame" (0053:597-611); ADR-0052 still says spaces refit "once a frame at O(S)" with the gate "≤ the mounted turned rows" (0052:368-373). The two ADRs state different gates.

## Merge (orchestrator)

Checked in code: typed.rs:1621 resizes a laid `free_cross` child's cross size in place; ADR-0052:55 lists `list_origin` and :306 limits `OwnBox` to `frame()`'s reads; ADR-0052:370-373 keeps the O(S) wording. Both CHANGED items and the 1071 mismatch stand. Codex marked 1044 FIXED on its own r1 scenario; Claude's narrower cases are separate inputs, so 1044 stays open.

Open for round 3 (the cap): 1044 (free_cross resize, list pivot), 1052 (oracle acceptance on the discontinuity), 1071 (one hit-space gate in both ADRs). Everything else resolved.

## Round 3 (verify only, the cap) — PASS

- Codex: 1052 FIXED. The hard-stop referee is an exact-area oracle (Sutherland–Hodgman clip, shoelace area), independent of the shader's antiderivative filter; t = x + y at 1.5 accepts 1/8 exactly within 1 code value (ADR-0053:707-730, :328). PASS.
- Claude: 1044 FIXED (`Cx::set_free_size` matches typed.rs:1621-1622; `List { origin }` carries list_origin; the §6 read table, ADR-0052:320-344, rows checked against typed.rs). 1071 FIXED (one rule in both ADRs: refit per scroll group, HIT-SPACE-MEASURE 1 group and 0 rows, ADR-0052:403-412, ADR-0053:611). PASS.

Merged verdict: PASS. All EXTEND-ADR issues (1044-1061, 1064-1074) resolved. Both ADRs stay **proposed** until the owner accepts them.
