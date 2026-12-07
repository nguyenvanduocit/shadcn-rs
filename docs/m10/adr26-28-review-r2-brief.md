# ADR-0026 / ADR-0028 review, round 2 of at most 3

Read /tmp/m10/adr26-28-review-brief.md first. It has the same rules, scope, classes and verdict format as round 1. STRICTLY READ-ONLY.

Round 1 had two reviewers, both FAIL:
- Codex: 13 important findings.
- Fable: 15 important findings.

I made the decisions in /tmp/m10/adr26-28-revision-r1.md (22 numbered decisions). The author rewrote both ADRs to apply them:
- docs/adr/0026-a-component-runs-once.md
- docs/adr/0028-a-frame-can-fork-in-release.md
- plan lines 693, 716, 719, 731, 803

The author made these choices to make the decisions writable:
- `Signal::new` gains `T: Clone`, and `Signal::opaque` is added for other types.
- Sampled-check abandon points are between steps and between relayout islands. The gate is 4 ms p99 for the first input after idle. The number is not measured.
- `Callback::trial_safe` is added.
- Left undecided:
  - Which process-wide counters the UI thread advances, and whether the style interner passes the Shared proof. Both are F1's work.
  - How a boxless `each` passes per-child layout parameters under ADR-0027 (not yet written).

## This round
1. For each of the 22 decisions, check whether the ADR text implements it correctly and consistently against the real code. Report only decisions that are NOT resolved, or that are resolved wrongly.
2. Find NEW important problems introduced by the rewrite:
   - contradictions between the two ADRs, or between an ADR and the plan or the unchanged ADRs 0013–0025;
   - decisions that would not work in the code;
   - anything that forces a rewrite of S8's ~75 components.
3. Judge the author's choices above. Is `T: Clone` on `Signal::new` sound for the code? Grep the `Signal::new` sites for non-Clone `T`. Is 2^16 px re-anchoring justified?
4. Do not re-raise round 1 findings that are now resolved. Do not re-argue the direction.

Final answer: PASS or FAIL, then the remaining important findings, nits, and out-of-scope items, each with its class, section or file:line, and a failure scenario. Be concise.

