# HIT-INDEX-GEN r1: review findings and fix decisions

## Codex (gpt-6.2-astra high, paseo f8dc8733): FAIL, 2 IMPORTANT, both reproduced

### 1. Class 26: an infinite clip is kept by paint but missed by hit

- **Input.** For the clip rect `[0, 0, +inf, 10]` and the pixel (5.5, 5.5), `holds` (clip.rs:198) says the clip keeps the pixel whole, so the renderer elides the ancestor clip (gpu/clips.rs:772).
- **The fault.** The new `kept_box` (clip.rs:132) gives that pixel hit coverage 0.
- **Why nothing caught it.** The table-walk referee shares `takes` and `coverage` with the index, so the generator cannot see this.

Repro:

```rust
let rect = [0.0, 0.0, f32::INFINITY, 10.0];
if super::holds(rect, [0.0; 4], [1.0, 0.0, 0.0, 1.0, 0.0, 0.0], 1.0, &[[5.5, 5.5]; 4]) {
    assert_eq!(super::coverage_at(rect, [0.0; 4], 1.0, [5.5, 5.5], 1.0, true), 1.0); // got 0.0
}
```

### 2. Class 13: a horizontal scroll turns a vertical miss into a full scan

- **Input.** 4,096 stacked boxes, with a miss 5 px above them.
- **Cost.** At x offset 0 the miss examines 1 candidate. At an x offset of 1e7, with the same boxes at the same screen place, it examines 4,371. The bound is 136 (clip.rs:2689).
- **Cause.** The new `ROUNDING` uses one magnitude for both axes, so a large x widens the y bounds. This happens in the box builder (clip.rs:772), in the query (:425) and in the compare (:1212).

### NIT

The non-finite clip regression test asserts only that the call returns. Make it assert `Ok(false)`, or the exact hit result.

### Counts Codex checked across 1,000 seeds

| generated | count |
|---|---|
| NaN | 3,032 |
| +inf | 2,000 |
| -inf | 2,001 |
| -0 | 3,636 |
| magnitude 1e7 or more | 5,996 |
| zero scales | 2,742 |
| flips | 5,737 |
| rotations | 17,430 |
| nested transforms | 12,405 |
| slop | 15,166 |

## Claude (sonnet, reviewer subagent): PASS

Claude ran the generator (600,000 points, 97,136 hit) and the broken variant (607 of 120,000), and both match the claims. 32 `clip::tests` pass.

Plausible findings:
- The referee shares `takes`, `coverage` and `kept_box` with the live path. This is the same gap as Codex 1.
- `kept_box` also makes an infinite width or height cover nothing. Claude did not check what the GPU side does; Codex 1 proves the GPU disagrees.

NIT: the rounding slack is added both in build and in the query, so the widening is up to about 2×.

## Merge (orchestrator)

Both Codex findings are IMPORTANT. Each has a run repro, and Claude's plausible finding is Codex 1 from the other side.

Fix decisions:

- **D1: hit and paint share one clip rule.**
  - **One normalization.** A non-finite clip edge must mean the same thing for the renderer's elision and coverage (`holds`, gpu/clips.rs) and for the hit (`coverage` / `kept_box`). Use one helper that both call, not two rules that happen to agree.
  - **Infinite edge.** An infinite edge is unbounded on that side, because that is what paint does.
  - **NaN edge.** For a NaN edge, first check what the renderer does now. If paint draws nothing, hit takes nothing. If paint's behaviour is undefined, make both "keeps nothing". Record the rule in a doc comment.
  - **Independent referee.** The generator gains a referee that does not share `takes`: for each generated clip and point, the hit coverage must agree with paint's decision (the elision `holds`, and the renderer's own coverage where it can be read). That check must catch Codex 1 when the fix is reverted.
- **D2: rounding is per axis.**
  - **Per-axis slack.** Each axis's slack comes from that axis's own magnitudes, in `HitIndex::build`, in the `Probe` and in the compare.
  - **Cost check.** Add a cost check to the generator: misses and hits at large offsets on one axis stay within the existing candidate bound. It must catch Codex 2 when the fix is reverted.
  - **Optional.** Removing the double widening (Claude's NIT) is optional, but if you touch that code, keep it in a single place.
- **NIT:** fix the regression assertion.
