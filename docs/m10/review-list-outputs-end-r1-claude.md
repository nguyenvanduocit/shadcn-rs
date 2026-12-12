# LIST-OUTPUTS-END r1 — Claude review

Saved by the orchestrator, because the reviewer agent cannot write files.

**Verdict: FAIL**, on one IMPORTANT finding (I1). `ListView::end_space` itself is correct.

## Checks

**Published value against the applied end space.** The reviewer compared the published value with three sources: the frame's `virtual-list-end` spacer, the scroll max (extent + end_space − viewport), and its own expected value. All three agreed at every step:

| Step | End space |
|---|---|
| Free | 0 |
| Row 98 `WhileGrowing` | 60 |
| Hold changed to row 99 | 80 |
| Release to Free (room kept) | 80 |
| Wheel up 30 | 50 |
| One-shot row 97 | 40 |
| End | 0 |
| Manual 30, set twice | 30 |
| Manual 0 | 0 |

**Write discipline.** The value is written in the same equality-gated `view.set`, in the same `publish` batch (`virtual_list.rs:3272`). Across 3 resting frames the owner ran 0 times, and a repeated `set_end_space(30)` caused no extra run.

**Class 35.** The referee's model is `manual.max(top + viewport − extent)`, checked against its own `Geometry` struct, which has its own `PartialEq`. Steps 32–34 change only end space. The engineer reports that the broken `ListView::eq` variant is caught at step 32.

**API snapshot.** Updated. Only the field was added.

**Tests.** 5/5 pass plain and 5/5 cold.

## IMPORTANT

**I1. message-scroller no longer follows an anchored reply that outgrows its room when `auto_scroll` is on.**

How it breaks:
1. `ListState::end_space()` now reads `view().end_space`, the last settled publication (`virtual_list.rs:2435-2438`). D427 asks for this.
2. `hold_settle` reads `before`, calls `place(s)`, then checks `before > 0 && end_space() == 0` to call `scroll_to_end()` (`message_scroller.rs:478-482`).
3. `place` sets `EndSpace::Natural` immediately, but the published view changes only at the next layout.
4. So the transition to 0 is never seen.

**Repro.** A 400×600 thread of 20 messages. An anchored turn is sent: m20 is 40 px and the m21 reply is 30 px. m21 then streams to 100, 300, 700 and 900 px. With `auto_scroll(true)`, m21's top stays at 136 at height 700, where it should be −100. That is the same result as with `auto_scroll(false)`.

**Why it is in scope.** The meaning of the accessor changed in this task, so its callers are updated in the same change (AGENTS.md). The engineer filed the caller fix as #1109 to LIST-OUTPUTS-PORT instead.

**Contract tests.** The `contract-tests:` line also misses every caller of `end_space()`:
- message_scroller tests;
- primitives `scroll_area.rs:574, 588`;
- `structure.rs:1089`.

**Fix options:**
- compare against the space `place` just computed, not a second accessor read; or
- keep a live-state accessor for read-after-write callers.

Either way, add the repro as a message_scroller test.

**Proposed failure class:** "A read-after-write moved to a published snapshot."
