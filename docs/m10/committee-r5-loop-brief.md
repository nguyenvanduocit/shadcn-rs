# Committee brief: the IMA-EDGE R5 depth-growth gate loop (#1148)

Repo: /Users/firegroup/projects/shadcn-rs, a Rust GUI toolkit. Read AGENTS.md (Principles and "How we decide
and build") and docs/process-loop-breaking.md first.

## User-visible goal
Layout of deep trees must not do more work per level as depth grows. A nested CSS/flex/grid tree of depth 128 must
not ask exponentially or quadratically more layout questions than depth 16. Peers have shipped bugs of this kind:
Flutter intrinsic exponential, Yoga/Taffy measure blowups, and Leptos/Chrome cases in references/. Built-in layouts
must have this property by construction. User layouts follow Compose's one-measure rule (D442, D443).

## History (the loop)
All of this is in docs/decisions.tsv and docs/research-2026-12-13-measure-bound.md §10–§15.

- **D440 to D442.** Per-node and per-edge question-count laws were tried and falsified (K0: 4,012 fresh and 5,944
  live violations). D442 dropped every count law. It checks growth on deep random chains instead (R5).
- **D444.** R5 became a "block rule". One deep tree repeats a 16-level block. The regime is pinned at MaxContent and
  at 0. The rule requires work(r+1) ≤ work(r), counted as every layout request on the main path, including cache
  hits, with exact projected keys (D441: a key is exactly what the run read; no tolerance).
- **D445.** Added a wants-baselines bit and 6 repetitions, gating blocks 2–4. This fixed real bugs (#1140, #1141).
- **D446.** "Forwarding a limit is not reading it." Grid asks for baselines only from contributors. The rule became
  8 repetitions, blocks 2–6 gated, failing on two or more strict rises. This fixed real bugs (#1142, #1143).
  Seven cases still failed (#1145). There, 1fr/2fr grid chains grew f32 widths to 9.6e31 px. Chrome saturates at
  2^25 px (LayoutUnit), and two arithmetic paths differed by one float step at about 6e25.
- **D447.** A fresh architect capped every length that crosses a node boundary at ±2^25 px, with the gate unchanged.
  It predicted the seven failures would pass, and said any split below 2^25 would come back as a "single
  computation" design and never as a gate edit.
- **Result after D447 (#1148):**
  - 15 in-domain failures out of 1,860 pinned cases, where there were 7 before. Of these, 14 have two rises and 1 has
    three. Another 26 have a single rise.
  - Examples of blocks 2–6 at MaxContent: 1120 1120 1120 1147 1187 · 1536 3155 6600 364 364 · 841 1039 1079 837 757 ·
    405 505 603 710 674.
  - Causes the engineer found:
    - E/3^k values from the saturated chain (568.24725 = 2^25/3^10 in f32) sit next to an ordinary 560 px track.
    - A column probe uses the widest contribution plus inset (`intrinsic.rs:714–716`), while the fractional track
      uses the available width (`grid.rs:810`). These produce different measured widths: 11 distinct at level 75,
      12 at level 91.
    - Seed 298 has genuinely different heights, 5018.222 vs 5018.3335, from ratio parents at 5024.222 and 5024.3335.
  - The cap costs ×1.030 instructions. The budget (D448) is ×1.003.
  - Chrome 145 differs on 1,708 boxes. 1,704 of them are labelled "path reached 2^25". 4 are a real correctness bug:
    seed 1000045 root height 5,592,530 vs Chrome 1,249.

## Evidence files
- docs/m10/ima-edge-handoff.md: the sections "r1 after D446" and "r1 after D447".
- docs/m10/ima-edge-d446.tsv and docs/m10/ima-edge-d447.tsv
- crates/gui/tests/typed_layout/depth.rs (the R5 drivers and mutations)
- crates/gui/src/layout/engine/ (intrinsic.rs, grid.rs, flex.rs, cache.rs, reads.rs)
- ADR-0055: docs/adr/0055-a-node-answers-three-questions-each-bounded-by-construction.md
- Peers: references/ (chromium, taffy, yoga, flutter, servo, ladybird, webkit). The refx CLI is at
  target/refx/release/refx; for example, `refx peers <contract> -a layout`.

## Constraints that must hold (AGENTS.md)
- Every step equals a cold rebuild.
- Each referee is independent of the live path. A deliberately broken variant shows it catches the bug. The four
  growth mutations must stay caught: +1 question per block, +1 per same-kind ancestor, h/h+1, and 2w/2w+1.
- D441 exact keys: a key is exactly what the run read.
- No tolerance that merges distinct geometry. Do not drop seeds. Do not hide Chrome divergences.
- Choose the simplest mechanism that gives the guarantee.
- The D443 and D448 performance budgets hold.

## The question
Root-cause the loop. Which is it?
1. The engine still has a real defect class that a single-computation design would close.
2. The R5 referee measures something other than growth: a deep random tree changes geometry per block, so the
   number of coincidentally equal probes flips. Is this a referee that "agrees with the bug" in reverse, a referee
   that flags non-bugs?
3. The 2^25 cap itself creates new distinct values.
4. A mix of the above.

Then propose the design that closes the class:
- What should the growth guarantee be, stated so a machine checks it exactly, without tolerance, and so that it still
  catches the four mutations?
- What changes in the engine, if anything?
- Should D447's cap stay, change, or go, given the ×1.03 cost and the new values it creates?
- What should IMA-EDGE do now? Should its already-correct work be split out and committed? That work is K2 admission,
  K3 model removal, #1139, #1142, #1143 and grid baselines, and it passes 674 seeds, Chrome and Taffy.

Apply at least three named mental models explicitly, for example first principles, inversion, measurement validity
(Goodhart / construct validity) and second-order effects. Read how at least two peers test layout growth or
complexity.

Answer in at most 60 lines:
- the diagnosis, with evidence (file:line);
- the guarantee and its referee;
- the engine change;
- the cap decision;
- the IMA-EDGE plan;
- what evidence would prove you wrong.
