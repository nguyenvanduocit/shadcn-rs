# K8-PORT round 2: fix brief (orchestrator, 2026-12-01). This is the last round (cap 2).

The Codex review returned FAIL with 5 IMPORTANT coverage findings (`docs/m10/k8-port-r1-codex.md`). All five were reproduced plain and cold.

One class covers all five. A test was marked legacy-only, or ported to a weaker path, although the behaviour it guards still exists on the run-once path through control nodes: `show`, `dynamic_view` and row setup in `component/control.rs`. The reviewer's probes show the original assertions can run on run-once, and they passed. Port each one. Do not delete any of them.

1. **`dispatch_turn.rs:429`.** Keep the panic on a structural source, not on a text binding. A `dynamic_view` source reads A and panics, while sibling B advances. The frame holds `["a 0", "b 1"]`. After A changes to 2, the frame recovers to `["a 2", "b 1"]`.
2. **Write refusal before mutation.** The tests are delete-list lines 7, 8 and 12. Port them onto a `show` predicate that writes. Cover two cases: a write on mount, and a write only after invalidation. Both must fail with "a render wrote live state" naming `show`, and the signal must stay unchanged.
3. **A sibling's effect shows in the same frame.** The tests are lines 10 and 13. Use a `dynamic_view` row whose effect writes an earlier sibling. One frame must show `["a 7", "b 7", "c"]`.
4. **The parent keeps its output after a child's effect panics.** The test is line 14 (`components.rs:676`). Keep the update to the child alone after the fault: `["parent on", "child 1"]`.
5. **The cold check continues after a fault with no dependencies.** The test is line 27. A `show` predicate panics on mount before it reads anything. An independent bound-text sibling counts its fork evaluations, and three updates must give 3.

Take these five tests off `docs/m10/k8-delete-list.md`. Re-check every remaining entry with the same question: does the behaviour still exist on run-once? Say in the report, for each entry that stays, why it does not.

## Rules

- Stay inside your claims.
- Run the touched targets plain and with `GUI_COLD_CHECK=1`.
- Run `python3 tools/score.py --measure --flows` and `tools/check.sh`.
- Add a "Round 2" section to `docs/m10/k8-port-r1-report.md` and reply. Don't commit.
