**4 IMPORTANT findings** from static review.

1. **`Closed` can precede actual microphone release.** `crates/gui-display/src/recognizer.rs:264–269`, `listener.rs:552–564`. Open successfully at 19.9 s, but delay the first audio buffer until after 20 s. `Slow` finds `Opening`, queues `Close`, then synthesizes `Closed` immediately. The UI can deliver `Ended` and publish `Idle` before the worker stops the engine or restores the audio session. No system call hung.

2. **Reopen can overwrite an iOS takeover.** `crates/gui-display/src/listener.rs:348–354,744–750`. Trigger an input change before first sound. Let `is_the_apps()` return false, then have the app change category before `l.microphone = None`. Drop correctly detects the takeover and skips restoration, but `Microphone::open` proceeds unconditionally and takes the recording category again.

3. **An app takeover can become recorded as GUI ownership.** `crates/gui-display/src/listener.rs:723–730,736–750`. Have the app change category immediately after GUI’s `set_category` succeeds but before `Category::of` captures `ours`. GUI records the app’s category as its own. On close, equality succeeds, so GUI deactivates the app’s session and restores the preceding category.

4. **A hung open can wait indefinitely if watchdog creation fails.** `crates/gui-display/src/listener.rs:200–209`, `crates/gui/src/speech.rs:198–203`. With the worker already running, exhaust thread creation capacity, start another session and hang its microphone open. The watchdog’s spawn error is discarded. The UI arms no opening timer for an accepted start, so `Asking` persists indefinitely without `Ended`.

**Verification limitation:** I traced these event orders against the diff and existing tests. I did not execute repros or access audio, permissions, or recognition. The checkout lacks the project’s `review` skill.