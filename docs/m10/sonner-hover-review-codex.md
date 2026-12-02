# SONNER-HOVER round 1 — findings

**IMPORTANT — A tall gathered toast exposes a large empty surface behind a short front toast.** At `crates/shadcn/src/sonner.rs:479`, gathering translates and scales each toast at its intrinsic height. The shared grid cell at line 486 bottom-aligns the tracks, and the gathered region at line 503 takes its height from the tallest track. A long description therefore still determines the height of its card after its content fades. The pinned Vega wrapper delegates to vue-sonner. Its gathered back-card rule sets the card height to the front toast's height before applying the depth transform (`crates/shadcn/verdict/node_modules/vue-sonner/src/packages/Toaster.vue:805–809`).

**Repro.** In a 640 × 480 measuring scenario, add a loading toast with a description view containing a 140 px high div, then a title-only loading toast. Settle, advance 500 ms, settle, and compare the two toast nodes' outside bounds. The back card measured 195.5 px high at y=246.5. The front measured 53.5 px high at y=402.5. The assertion allowing up to 16 px between their top edges failed at 156 px in both plain and cold runs. The fixture uses no toast class override. Preserve the back card's intrinsic height for expansion and constrain its gathered surface to the front height. Cover both poses in the regression test.

## Other checks

- Class 13 measurement passed. `python3 tools/score.py --measure` exited 0 across 69 cases with zero regressions and zero failed commands. Toast open recorded 11 bindings, zero setups and zero unmounts. The added height and offset calculations inspect at most three visible entries.
- All three Sonner unit scenarios passed plain and with `GUI_COLD_CHECK=1`. They cover bottom-right anchoring, expanded order and 14 px gaps with unequal heights, back-content opacity, focus retention, unchanged setup and unmount counts on hover, and expiration exactly three seconds after resuming a four-second timer paused at one second.
- A second temporary scenario entered, left, and re-entered at 80 ms intervals. Setup and unmount counts held through reversal. Dismissing the middle toast while hovered left two cards. Adding a new toast restored the 14 px gaps and placed it at the original front bounds. Both modes passed. This probe checked the end geometry and identity counters. It did not compare pixels during reversal. Both temporary probes were removed.
- Rows are limited to three and keyed by toast ID. Rendering them in reverse puts the newest on top. The gathered and expanded docs shots show that ordering and the content fade endpoints. Upstream supports top placement by reversing the lift sign. The Rust public toaster exposes only bottom-right placement, so top placement has no runnable case in this diff.
- Vega at port 5355 scored 100/100 on all three demo comparisons at shadcn-vue pin `d1bf1b3a`. Those comparisons capture the triggers. The unequal-height repro exercises the open stack.
- The pinned docs motion test exited 101. Seed 17 reached 850000006 ns and reported `previous-commit-ui` on enter. This is the issue 283 timestamp. The runner stops at its first failure.

## Round 2

**NOT FIXED against the requested exact-gap check.** The original oversized peek is fixed. With a 140 px description behind a title-only toast at 1× scale, both gathered cards measured 53.5 px high and the back card peeked exactly 14 px. On hover its height reached 111.5085 px at 100 ms and its independently measured full height of 195.5 px at 400 ms. The front card held its bounds.

The expanded gap measured **14.5 px** in both plain and cold runs. The temporary repro failed only its final exact-gap assertion and has been deleted. The permanent regression test `tall_back_toast_peeks_then_grows_to_fit_its_description` also failed both ways at `crates/shadcn/src/sonner.rs:813`. Adding 14 px to the back card's bottom gave y=402.0, while the front card started at y=402.5.

`cargo test -p shadcn --example docs motion_check_sonner_hover` passed. The scoreboard recorded four bindings, zero setups and zero unmounts for toast open, within the 11-binding limit. The overall measure run exited 0 with 69 cases, zero regressions and one failed command.

## Round 3

**PASS — exact gap FIXED.** The recreated round-2 repro, the permanent tall-back regression, and the pinned docs motion test each passed plain and with `GUI_COLD_CHECK=1`. At 1× the gathered peek was 14 px. The back card grew from 53.5 px through 111.5085 px at 100 ms to its independently measured 195.5 px height at 400 ms. Its expanded bottom was y=388.5 and the anchored front began at y=402.5, an exact 14 px gap.

**Layout cost.** Two equal-height toasts isolated the animated inset from height changes. Across 20 frames sampled 20 ms apart during expansion, each frame recorded 10 layout queries, five cache misses, two container placements, zero leaf measures and zero bindings. Holding the back toast's inset at zero eliminated those layout queries. The first sample after the transition (420 ms) also recorded zero layout queries.

The inset added nine child-slot inspections per active frame with the toaster alone, with four background rows, and with 64. Total inspections rose with background size in both the control (8, 16, 136) and the animated run (17, 25, 145). The probe found no additional background-dependent work attributable to the inset. The release overlay harness recorded four bindings, zero setups and zero unmounts on toast open. The temporary probe was removed.
