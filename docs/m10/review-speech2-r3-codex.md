2. **ACCEPTABLE** — `listener.rs:217–225, 508–515, 344–348`; ADR-0061:186–191. A tap admitted before Stop may append its already-recorded buffer afterward. The worker waits for that tap before `end_audio`. Cancel discards the session, so subsequent results are ignored (`recognizer.rs:221–225, 336–339`). No concrete user-visible harm under the revised contract.

3. **FIXED** — `listener.rs:392–395, 517–519, 536–548`; `recognizer.rs:235–242, 259–262`. Recognition-task creation returns before microphone opening. Engine startup returns before the gate becomes Open. Until then, no Sound can transition the session to Listening, so Slow remains effective.

**Regression — FIXED** — `listener.rs:333–340, 455–461, 508–530, 593–601`. An admitted old tap completes before gate closure. Otherwise it observes Closed and returns. The replacement opens only after the old microphone drops. No stale append or limit revocation crosses that boundary.

**New IMPORTANT problem — none identified.**

- **Deadlock:** Drop closes and releases the gate before `removeTap`, engine stop and observer removal. Engine start runs without the gate. Posts enqueue platform events without waiting for worker completion (`window.rs:3750–3752`).
- **InputChanged:** If the observer wins during startup, it closes the gate and posts once. Startup subsequently sees Closed and cannot reopen it. If Sound wins first, the change ends the listening session (`recognizer.rs:245–257`).
- **Termination:** Opening retains Slow across retries. Once listening, missing buffers trigger the worker watchdog (`listener.rs:402–415`).

Static verification only. No live audio operations or tests. The project review skill was absent from this checkout.