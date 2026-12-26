1. **NOT FIXED** — `recognizer.rs:259–276`, `listener.rs:346–358,563–568`. The original delayed-buffer case is fixed. However, `Opened` → `InputChanged` → clear `opened` → queue `Reopen` → `Slow` before the worker processes `Reopen` still synthesizes `Closed` while the previous microphone remains held. No hang is required.

2. **ACCEPTABLE** — `listener.rs:352–358,753–760`, `ADR-0061:173–182`. The remaining race is acceptable under the documented requirement that the app end dictation before taking the audio session. The ownership check remains useful defensive protection.

3. **FIXED** — `listener.rs:728–740`. A different category on readback returns `Interrupted` before constructing the ownership guard or activating the session. The original takeover sequence no longer triggers restoration.

4. **FIXED** — `listener.rs:202–213`, `recognizer.rs:269`. Watchdog creation precedes `Open`. Spawn failure posts `Over` and returns without issuing the opening order.

**IMPORTANT regressions introduced by these edits:** None. Finding 1 is a residual instance of the original defect.

Static verification only. No audio, permission, recognition or test operations were performed. The repository’s review skill was unavailable.