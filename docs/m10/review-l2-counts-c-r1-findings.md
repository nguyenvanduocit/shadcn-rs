# L2-COUNTS-C r1, merged findings (r2 brief)

Reviews: Codex FAIL (`review-l2-counts-c-r1-codex.md`), Claude PASS (`review-l2-counts-c-r1-claude.md`).
Canonical: the brief `l2-counts-c-handoff.md` and D095. This is round 2 of cap 3. In r2 the kept reviewers verify
only.

## IMPORTANT

### F1. A baseline row lays out a percentage-height child before the ratio stop
Codex reproduced this plain and cold: child layouts `[2, 1]`.

**Code path:**
1. `preliminary` calls `calculate_children_base_lines` (flex.rs:486) before the row reaches `stops` (flex.rs:500).
2. That function runs `RunMode::PerformLayout` on each baseline participant (flex.rs:1778).
3. So a `50%`-height child is laid out at the ratio's height, 15 px.
4. `with_ratio` then reruns the row at 60 px (sizing.rs:323), and the child is laid out a second time.

Claude's baseline rows passed only because their children's layouts did not depend on the container height, so the
cache served the second question.

**Fix:** move the stop decision before the baseline pass. When the ratio's height will not hold, decide before any
child runs `PerformLayout`. If a row's content height needs the baselines first, compute the baselines without a
final layout (a size-only question), or stop the row before its baseline pass. Find which of the two is sound.

**Tests:**
- Use Codex's repro (in the Codex report) as the red test.
- Extend the generator's `RATIO_SEEDS` so it makes baseline-aligned rows with percentage-height or fill children,
  and show the broken variant is caught there.
- Boxes stay equal to the whole-run variant on all four schedules.

## NITs (fix in r2, they are small)
- **N1.** typed_layout.rs:5375 and the body of issue 1027 cite `l2-counts-c-seedscan.log`. Point both at the `.txt`,
  and refine issue 1027 with `guard.py ac` if its text names the `.log`.
- **N2.** The one-layout gate reads `Passes::layouts`, which is counted only under `debug_assertions`. Make the gate
  say so: fail loudly, or skip with a message, when it runs without those counts.
- **N3.** The ADR says a block with a ratio still lays its children out twice, but the reviewer could not reproduce
  it in six shapes. Give the claim a repro, or remove it.
