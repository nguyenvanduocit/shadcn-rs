# ADR-0026 / ADR-0028 review, round 3 of 3 (the last)

Read /tmp/m10/adr26-28-review-brief.md first. The rules, scope, classes and verdict format are the same. STRICTLY READ-ONLY.

## History
- **Round 1:** both reviewers FAILED. Decisions: /tmp/m10/adr26-28-revision-r1.md.
- **Round 2:** both FAILED (Codex 13, Fable 11). Decisions: /tmp/m10/adr26-28-revision-r2.md. The main one, decision A, is that a fork never commits: a `Trial` only observes, and to apply a trial its input is replayed live and the result checked. The others:
  - **B:** trials are opt-in per app root, and a double run detects state hidden in app closures. Also a lint against `Signal<Cell/RefCell/Rc…>`, and `T: Clone` from K4a.
  - **C:** the final signatures land at K4a, so S8 is written once.
  - **D and E:** specific fixes.

The author applied round 2 to:
- docs/adr/0026-a-component-runs-once.md
- docs/adr/0028-a-frame-can-fork-in-release.md
- docs/plan-2026-11-21.md
- docs/adr/README.md

The author made these choices, and I accept them:
- A slot retires when its generation passes 24 bits.
- `clipboard::write(text: String, answer: Port<Wrote>)`.
- `Trial::run(&Input) -> Observation`.
- An abandoned sample's values are parked and dropped at the next idle.
- The cfg counts are 22/44/61.

The author left open:
- Which counters F1 covers.
- Whether any non-Clone signal types remain after the derive pass.
- The layout params of a boxless `each`, which ADR-0027 will settle.

## This round
1. For each decision in revision-r2, check that the text implements it correctly and consistently, against the real code. Report only what is unresolved or wrong.
2. Find NEW important problems introduced by the rewrite, especially in the no-commit trial model:
   - Is "replay live and compare" actually checkable? Think about nondeterminism: time, async answers, randomness.
   - Is the double-run detector sound? Does it have false positives or false negatives?
   - Does anything still assume commit?
   - Do the two ADRs contradict each other, or the plan, or ADRs 0013–0025?
3. Rank as IMPORTANT only what would make the design wrong, unbuildable, or force S8 to be rewritten. Anything else is a nit.

Do not re-raise resolved items, and do not re-argue the direction.

Final: PASS or FAIL, then findings with class and section, each with a failure scenario. Be concise.

