# LIST-HEAP-GROWTH r1: Codex review (paseo f01bf748)

**Verdict: FAIL**

## What held

**The fix stops the compositor growth.**
- Release workload: 50 wheel steps, then a jump back, repeated over the same rows.
- With the fix, the live heap grew 0 B from round 64 to round 128.
- With the broken variant, it grew 98,304 B on the same workload.
- The 8 KiB threshold tells the two apart.

**The 64-step cap:**
- It keeps samples in order.
- The time-window answer is unchanged for evenly spaced rates up to 420 events/s.
- Once full, each push shifts 64 entries (1,536 B) and allocates nothing in steady state.

**The two other failures:**
- They cover device-recovery input latency and presentation callbacks.
- Neither drives wheel history.

The temporary repro file is deleted.

## Findings

**IMPORTANT: field replay keeps one presentation per drawn frame.**
- Repro `field_replay_frames`:
  - A static page was replayed with 2,048 recorded draws, and no later input referenced those frames.
  - Replay returned `Clean`.
  - The live heap was 9,535,947 B at draw 1,024 and 10,171,195 B at draw 2,048, a rise of 635,248 B.
- Code path: the public field-replay path inserts each `Shown` into a map keyed by frame number and keeps that map
  for the whole playback.
- This store has a different owner from the scroll history.
- Code: crates/gui/src/field/replay.rs:863, crates/gui/src/compositor/replay.rs:1713.

**IMPORTANT: the far-jump test only proves a repeated destination.**
- Repro `disjoint_windows`:
  - Each round jumps to row `round × 10,000` and back to row zero, on a 10M-row list with two row heights.
  - From round 64 to 128, the live heap grew 41,552 B, and retained height runs rose from 706 to 1,401.
  - By round 512 there were 5,570 runs.
- Code path: layout records each measured row in the list's extent tree.
- This serves scroll geometry, but it needs an explicit disposition against the handoff's requirement on memory
  growth with distinct rows visited.
- The existing test jumps to the same fraction every round.
- Code: crates/gui/tests/list_heap.rs:207, crates/gui/src/list/virtual_list.rs:2864.

**PLAUSIBLE: a flat heap in the live app loop is unverified.**
- Repro `live_repeated_windows`:
  - It drove 128 same-row rounds through the real UI and render threads, with an offscreen surface.
  - It checked the displayed offset after the scroll and after the jump back, and drained the offscreen diagnostics.
  - The live heap was 12,096,899 B at round 64 and 12,626,319 B at round 128. Samples in between went up and down.
- This shows a 529,420 B difference, but it does not identify a growing store, and it does not show a leak in a
  native window.
- Code: crates/gui/src/app.rs:2714, crates/gui/tests/list_heap.rs:139.

## Round 2 verify (Codex, same agent)

**Verdict: FAIL.** All eight `list_heap` tests passed in three release runs in a row.

| Finding | Status | Evidence |
|---|---|---|
| A store besides the extent tree growing per distinct row | **NOT FIXED** | The fresh-jump control grows 12,000 B against an allowance of 16,384 B. Adding a vector that keeps 2 bits per distinct row (9,623 rows) brings it to 15,072 B, and the referee still passes. The extra 3,072 B is above the 1 KB slack but fits inside the unused extent-tree allowance (80 B per run allowed, against 69 measured; list_heap.rs:256). A leak of 1 B per row is caught. |
| Extent-tree growth | **ACCEPTED-AS-FILED** | Filed as #1076. `disjoint_windows` again grows 41,552 B from round 64 to 128, with 706 → 1,401 runs. |
| Referee sensitivity on repeated rows | **FIXED** | 0 B from round 64 to 160 in all three runs. The 32 B/round leak grows 6,144 B and is caught every time. The check did not flake. |
| Field-replay `Shown` map | **ACCEPTED-AS-FILED** | Filed as #1077. |
| Heap in the live app loop | **NOT FIXED (still PLAUSIBLE)** | There is no new evidence on the live loop. |

## Round 3 verify (Codex, same agent)

**Verdict: PASS. The finding is FIXED.**

- **Distinct rows.** Judged over rounds 160 to 400, the control grows 25,304 B against an allowance of 26,136 B. With 2 bits kept for each of 24,023 distinct rows, growth is 29,400 B, and the referee catches it.
- **Tree bytes are exact.** They match the allocator after every update: 52,400 B for 802 runs, and 352,464 B for 5,271 runs.
- **No release cost, no API change.**
  - The three accessors build only under `cfg(test)` or the `testing` feature.
  - None of them appears in `docs/api/gui.txt`.
  - The two that code outside the crate can reach are `#[doc(hidden)]`. The third, `SumTree::heap_bytes`, sits in a crate-private module.
