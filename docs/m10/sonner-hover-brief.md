# SONNER-HOVER: the toast stack expands and gathers smoothly on hover (the user, 2026-12-02)

**Why.** The user saw Sonner glitch when the pointer hovers its stack. MOTION-CHECK caught it (issue in
`docs/issues.tsv`, MOTION-CHECK row; pinned red test `cargo test -p shadcn --example docs motion_check_sonner_hover`,
seed 17; strip `target/motion-check/sonner-hover-stack-17-450000000-pop.png`).

Open Show Toast, Success, Info; wait 450 ms; hover the toaster. In the strip:
- the stack jumps at once from bottom-right to a column near the centre, and back;
- the expanded toasts behind the front one show empty boxes (no title or description);
- `stack()` in `crates/shadcn/src/sonner.rs` switches flex direction Row/Column and the children Absolute/Relative
  immediately, while `toast_box` declares 400 ms transform transitions, so nothing animates.

**Target (upstream Sonner / shadcn-vue, Chrome).**
- Gathered: toasts stacked at the corner, back toasts offset upward and scaled down, only the front toast's content
  visible.
- Hovered: each toast slides to its own slot (front at the bottom, gap 14 px upstream `gap`), full height, content
  visible, all within the declared transition; the toaster stays anchored at its corner.
- Leaving gathers them back the same way. Timers pause while hovered and resume after.

**Shape.** Keep one layout for both states and animate offsets and scale as transforms (the Sonner way: every toast
is absolutely placed in the corner, its `translateY` and `scale` are computed from its index, the heights of the toasts
in front of it and the expanded flag). Don't switch the container between row/column/absolute. If this needs a gui
contract change, stop and file it (port lane).

**Lane: port** (D112), cap 2. Claims: `crates/shadcn/src/sonner.rs`, this brief. Tests: add scenarios beside the
existing sonner tests (ask the orchestrator for the path if it is under a claimed directory) for gathered, expanded,
gap and order, and timer pause, plain and `GUI_COLD_CHECK=1`. The MOTION-CHECK pinned test
`motion_check_sonner_hover` must turn green. Run vega verdict on `sonner` (`VERDICT_PORT=5350`) and
`python3 tools/score.py --measure` (exit 0). Look at a few frames of the strip yourself. Don't commit.

### Round 1 evidence

The original seed-17 run failed on hover at 450 ms. With bottom-anchored toast tracks and measured transform
offsets, that comparison passes. Three Sonner scenarios pass plain and cold, including unequal-height toasts
with 14 px gaps, content visibility, focus retention, and countdowns resuming with the time left. All three
Vega demos scored 100/100. The gathered and expanded shots are in
`target/motion-check/sonner-hover-verified/sonner/`.

The pinned test still fails plain and cold at 850000006 ns, as the 400 ms transform finishes. The compositor
and UI draws differ on the back two toasts. The engine dependency is filed under SONNER-HOVER / POST-RELEASE
in `docs/issues.tsv`. Its four-frame strip is `target/motion-check/sonner-enter-17-850000006-compositor-ui.png`.

The first measurement run found 12 bindings on toast open against the baseline of 11. The gathered region
read the height cache, so measuring the first toast ran its height binding again. Bottom-aligned tracks now
share one grid cell. The gathered region takes its intrinsic height from that cell and reads the measured
heights only for expansion. The release overlay harness reports 11 bindings, zero setups and zero unmounts
on toast open. All three scenarios passed again, plain and cold. The final `python3 tools/score.py --measure`
run exited 0 with 69 cases, zero regressions and zero failed commands.

### Round 2 evidence

The reviewer's 140 px description reproduced a 156 px difference between the gathered cards' top edges.
`tall_back_toast_peeks_then_grows_to_fit_its_description` now checks a 14 px difference, equal gathered
heights, an intermediate height at 100 ms, full height and gap at 400 ms, and the return to the original
pose. The card clips its contents and animates between measured heights. Its inner box keeps measuring
the intrinsic content while clipped. A shared computed style applies the toast class once to both boxes.
The custom-height grid scenario now expects the front card's 60 px height for both cards.

All four Sonner scenarios and the pinned motion test passed plain and cold. Toast open measured four
bindings, zero setups and zero unmounts. Vega scored 100/100 on all three Sonner demos.

The round 2 workspace measurement run exited 1 with 68 cases, four regressions and two failed commands.
Toast open remained at four bindings. The increases were data/accordion (3 to 4), docs/navigate (387 to
394), docs/sort (406 to 571), and docs/filter (1197 to 1692). The accordion finding is filed for its style
owner. The three docs regressions are tracked by APP-DOCS in `docs/issues.tsv`.

### Round 3 evidence

With the front toast 53.5 px high at 1×, the expanded transform rounded the required 67.5 px offset to
68 px. The permanent test reproduced the 14.5 px gap. The expanded slot now uses an animated relative
top inset, which retains the fractional layout coordinate. The unchanged exact 14 px assertion, all four
Sonner scenarios, and the pinned motion test pass plain and cold. Toast open still measures four bindings,
zero setups and zero unmounts.
