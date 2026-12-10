# D334 (gpui research follow-ups): status, 2026-12-10 23:15

The heartbeat "D334 supervisor" (paseo 574b8819, every 15 minutes, expires 2026-12-11 09:00) drives this work.

Timeline and rules:
- 22:05: the owner stopped all work.
- 23:05: the owner resumed it ("rồi giờ xong chưa").
- Under D336, only the merger (0292b95e) commits. Requests go through `guard.py merge`.
- STEADY-INSTR committed 6459ad81. That released app.rs and tools/measures.txt.

Research notes:
- docs/research-2026-12-10-gpui-{hang-journal,bounds-tree,layout-cache-truncation}.md
- docs/m10/research-gpui-hang-peers.md

| task | state | next step |
|---|---|---|
| TIMER-SPAN | **done**, 314d0ef2 | — |
| SLEEP-EPOCH | **done**, a9fdb1e8 | — |
| INSTR-THREAD | r2 PASS; rustfmt applied | merge request #6 with the merger |
| HIT-INDEX-GEN | check PASS; 2 clip.rs bugs fixed; generator at 1,000 seeds; broken variant caught | r1 review running (Codex f8dc8733, Claude); brief docs/m10/review-hit-index-gen-r1.md |
| TEXT-CUT-CLUSTER | check PASS; tests green plain and cold; issues 933 and 935 filed | r1 review running (Codex 255730e3, Claude); brief docs/m10/review-text-cut-cluster-r1.md |
| CANVAS-TOPMOST | 4 red tests fixed; round-join cusp bug fixed in path_compute.wgsl and outline.rs; the orchestrator restored the REVERT-A probe at 23:05 | engineer: remaining reverts, shader parse check (motion_check_overlay), 1M removal cost, note, check.sh; then r2 verify |
| PLOT-HOVER-SCALE | fix in interact.rs; repro green | engineer: nearest-dot gap under non-uniform scale, revert, check.sh; then r1 review |
| LAYOUT-MEASURE-COUNT | started 23:13; claims layout/patch.rs plus a new test file | engineer at work |
| TIMER-SPAN-REDRAW | started 23:15 (D337, issue 943); claims app.rs and profile/wire | engineer at work |
| HIT-TABLE-MEASURE, DRAW-BATCH-COUNT | planned; tools/measures.txt is free now | start when an engineer slot frees (4 running) |
