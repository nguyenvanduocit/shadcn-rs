# FIELD-GATE round 1: Claude review

**Verdict: PASS.** No IMPORTANT findings.

## Checks

1. **Every writer goes through the gate.**
   - `phase`, `begin_line`, `start_frame` and `cancelled` all go through the gated `published()` (`replay.rs:169-176`).
   - `publish_time` (`replay.rs:150-158`) carries its own `field_world_is_live()` check.
   - `PUBLISHER` is installed on the replay thread before the engine starts.
   - The watchdog writes `cancelled` from its own thread, which is outside any world.
2. **No live frame sees the world as not live.**
   - `field_world_is_live` is false only while a cold frame is open or while `REGISTRY` is mutably borrowed. No live caller runs inside that borrow.
   - A fork counts as cold only in debug, so release progress cannot be lost.
   - A nested cold frame is refused by an assert.
   - On a panic in a cold frame, `teardown` drops its writes and `restore()` returns to live.
3. **The test fails without the gate,** shown by the code path. `PUBLISHER` is `Shared` with a cold frame, so `phase(Line)` inside the cold frame would overwrite the live `Setup`. The engineer observed that failure before adding the gate.
4. **Cold readers keep what they need.** `cancelled()` is read only by the driver. Clock reads use `origins()` and `is_ui()`, which are not gated.

## NITs

- `publish_time` has its own copy of the world check. Routing it through `published()` would leave one gate.
- The regression test exercises only `phase`. The other writers share the same gate.

## Commands run

`cargo test --locked -p gui --lib field`, plain and with `GUI_COLD_CHECK=1`: 63 passed each time.
