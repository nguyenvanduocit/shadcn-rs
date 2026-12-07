# Scroll — fix round 13. Reviews r13: Codex FAIL 5 (6 public repros; /tmp/m10/wavec-a-codex-r13.md; full code: paseo get_agent_activity fe1d0fd8-a88f-4d92-a128-137e87d6b8b0 limit 1), Opus FAIL 2 (repros run; I1 = Codex 1).
FIRST STEP: every repro as a regression test, shown failing. Opus I2 is racy, so make it deterministic with a gate that holds the device rebuild.

## Why the class is still open
Round 12 made a handshake for the latch, but accepted input is still a set of pieces each handled by hand:
- the fling is outside the record (Codex 1, Opus I1);
- the Returned token waits on a device rebuild (Opus I2);
- a terminal failure kills the fallback owner (Codex 2);
- motion is accounted in three places that round differently (Codex 3, 4);
- the matrix cannot see these: it has no compositor fling, no UI-take latency, accepts zero owners, skips missing frames, and counts an empty latency set as 0.

## Decisions: close it by construction
1. **Accepted input is one closed record.**
   - Define `Accepted` as a struct that contains EVERYTHING the compositor holds of accepted motion:
     - outbox sums;
     - the latch;
     - the gesture's predictor rest;
     - a running fling as data (its start time, start velocity and curve parameters — a deterministic function of time, so the UI continues the same curve and ends where the compositor would have);
     - snap and overscroll targets;
     - thumb drag.
   - `take_accepted` builds it by EXHAUSTIVE destructuring of the compositor's gesture and scroll state (`let Gesture { a, b, .. } = ...` with no `..`), so adding a field without handing it over is a compile error.
   - Settle hands the fling over rather than stopping it. A hidden or occluded window does not end a fling either: it continues on time, as in r12 item 3.
   - Test: Opus a_fling_settled_by_a_fault_ends_where_the_fault_free_fling_does and Codex fling_recovery, both with compositor flings on.
2. **Recovery never blocks input.**
   - `Returned` needs no device: answer it in divert once the Latch is drained.
   - `recover()` makes the device the non-blocking way `ensure_device` does (helper thread, input served meanwhile).
   - The whole render-thread body, including divert and recover (Compositor::after, Glyphs::for_os), runs under one catch, so any panic becomes Failed (Opus plausible).
   - Test: Opus I2 with a held rebuild; the UI's take latency stays under 16 ms.
3. **Terminal render failure keeps the fallback owner.**
   - After the rebuild limit, the UI stays alive and keeps taking input directly, as ADR-0033:183 says. Input still routes and handlers still run; the window shows the last frame or an error surface.
   - The UI does not Quit, and direct sends never go to a dead channel.
   - Test: Codex terminal_fallback.
4. **One exact motion account.**
   - Scroll positions in the model are exact fixed-point integers (i64 in 1/256 px units or finer, so no f32 absolute rounding at 36,000,000 px).
   - Every delta is accumulated with its remainder carried, so sub-grid motion is not lost: 1024 × 1/1024 px = 1 px.
   - The predictor's "applied" IS the position change — one source of truth, so frame scheduling cannot change the result.
   - f32 appears only at the GPU boundary, relative to a layer origin.
   - Jumps and range ends land on the same integer grid, which closes the admitted off-grid cases.
   - Tests: Codex fine_motion, deep_scroll (36M px, ticks vs no ticks), off_grid_jump. Plus a property test: random deltas × random frame schedules give an equal final position.
   - Record the Chrome divergence (Chrome keeps float offsets) in ADR-0033, with why this is better.
5. **Mailbox reclamation on dispose.** Disposing a scope (or dropping the last sender) frees the handler at once; it does not wait for a future delivery to that address. Test: Codex retired_mail. Also check repeated create and dispose for growth.
6. **The matrix proves what it claims.** It must:
   - enable compositor flings on every platform in the matrix;
   - measure the UI's take latency (not only the forwarding hop), with an empty sample set as a failure;
   - require exactly one owner at every transition (zero owners fails);
   - fail on any live frame missing in replay;
   - simulate faults during divert, during a helper-thread device remake, between Returned and Restored, and after the terminal limit.
   - Check it can fail: each of decisions 1–5 reverted must make the matrix fail. Report which.

ADR-0033: the closed Accepted record, non-blocking recovery, terminal fallback, the exact motion account, and the matrix checks.

Files others edit:
- clip r15: engine::turn — it may wrap window.rs/app.rs entry paths and mailbox delivery. Coordinate by re-reading before each edit; tell me if `turn` and your mail and pull hand-off conflict.
- F1: engine fork/registry/release.

Checks: fail-without; fmt; clippy -p gui -p gui-display --all-targets -D warnings; gui lib plain + GUI_COLD_CHECK=1; layers/interaction/presented_routing/shown_frames/compose_alloc; gui-display; primitives scroll_area; shadcn message_scroller; stress threads release; the 20k measurement still holds.
Report as before.
