## Findings

**Six IMPORTANT findings.** These are static code-path findings with concrete event orders. I did not execute reproducers, as requested.

1. **IMPORTANT — A cancelled session can still open the microphone.**  
   `crates/gui-display/src/listener.rs:419–465, 192–200`

   **Trigger:** The worker passes the `wanted == id` check at line 419. While it is acquiring the audio session or constructing the engine, the platform cancels A and starts B. The worker still installs A's tap and calls `startAndReturnError`. A can capture and append audio before the second identity check at line 465. The same race exists on reopen.

   **Suggested fix:** Give each opening attempt a revocable permit, check it immediately before starting, and gate the tap on that same permit. Coordinate cancellation with the transition into `start` so an already-revoked attempt cannot initiate capture. Account explicitly for cancellation during an in-flight system call.

2. **IMPORTANT — Stop, Ended and window teardown can precede actual microphone closure.**  
   `crates/gui-display/src/listener.rs:73–77, 192–200, 319–325, 449–459`  
   `crates/gui-display/src/recognizer.rs:334–344`  
   `crates/gui/src/window.rs:3143–3153, 3370–3374`

   **Trigger:** A is listening. The platform processes Stop, cancellation, backgrounding or a terminal result. It clears `wanted` and queues an order, or drops the sender. The tap checks only its separate `open` flag, which remains true until the worker drops `Microphone`. The app can receive `Ended` while the tap continues appending audio. Window closure and quit likewise have no worker completion acknowledgement.

   The audio limit has a related problem. The tap stops forwarding buffers and posts `Over`, but the engine continues running until the platform processes that event or the dead-input watchdog eventually intervenes.

   **Suggested fix:** Revoke capture immediately through shared session state. Send the limit directly to the worker as well. Return a teardown acknowledgement before publishing the terminal event, with a bounded shutdown strategy that keeps the main thread free.

3. **IMPORTANT — A blocked engine start disables the watchdog indefinitely.**  
   `crates/gui-display/src/listener.rs:273–285, 329–368, 371–380, 463`

   **Trigger:** `startAndReturnError()` blocks indefinitely. The only worker is inside `Microphone::open`, so it cannot execute `look()`, consume Close, or process another Open. The session remains Asking indefinitely. Cancelling it allows another logical session to start, but that session's Open queues behind the blocked call.

   The same dependency exists if recognition task creation blocks after the engine starts.

   **Suggested fix:** Supervise opening independently of the worker performing the blocking call. Expire the session, revoke its capture permit and reject or defer subsequent opens until ownership is resolved. A timeout alone cannot guarantee physical closure of a hung native call, so document and address that limitation explicitly.

4. **IMPORTANT — A hidden window can start a new recording.**  
   `crates/gui/src/window.rs:868–879, 3111–3131, 3743–3755`  
   `crates/gui-display/src/listener.rs:90–99`

   **Trigger:** In one UI turn, the app requests Close with `CloseAction::Hide` and starts dictation. `follow` sends window actions before speech asks. `show(false)` ends any existing session, then the queued Start passes the `state.is_some() && !event_loop.exiting()` check and opens the microphone behind the hidden window. With a first session, the hide notification may also precede observer installation.

   A delayed Start after minimisation or iOS background entry has the same problem. Hidden is treated as a one-time event.

   **Suggested fix:** Maintain explicit eligibility to record across hide/show, minimise/restore and background/foreground transitions. Reject Start and permission completion while ineligible. Keep ordinary macOS occlusion separate, since recording behind another window is intentional.

5. **IMPORTANT — The no-input guard checks the wrong side of the audio node.**  
   `crates/gui-display/src/listener.rs:425–431, 798–801, 816–827, 836–840`

   **Trigger:** Hardware input is unavailable or becomes unavailable during a route change. The node's output format can remain configured while its hardware input format is invalid. `format_of` reads `outputFormatForBus(0)`, accepts the configured format and proceeds to install the tap and start the engine.

   The local SDK's `AVAudioEngine.h:459–463` explicitly specifies the input node's **input format** for determining hardware availability and warns that attempting unavailable input can raise an Objective-C exception. The NSError return path does not contain such an exception.

   **Suggested fix:** Check `inputFormatForBus(0)` for hardware availability and validate the tap's output format separately. Contain exceptions at the Apple boundary for the remaining disconnect race and convert them to a typed failure without exposing exception messages.

6. **IMPORTANT — Failed iOS acquisition can deactivate an audio session it never acquired.**  
   `crates/gui-display/src/listener.rs:575–603`

   **Trigger:** The app already has an active audio session. `AudioSession::take` constructs its cleanup guard at line 586. Changing category fails at line 592, so `?` drops the guard. Its destructor unconditionally calls `setActive(false, NotifyOthersOnDeactivation)` even though dictation never successfully changed category or activated the session. An activation failure also runs unconditional deactivation. Both cleanup errors are discarded.

   **Suggested fix:** Track successful category changes and activation separately. Roll back only completed acquisition steps, preserve pre-existing ownership where supported, and handle restoration failures explicitly. Keep the successful teardown order of stopping the engine before deactivation and category restoration.

## What I checked and found sound

- **Late permissions:** `recognizer.rs:214–217, 288–312` requires both the matching session ID and permission phase. An answer processed after cancellation cannot advance another session.
- **Exactly-once delivery:** `recognizer.rs:315–353` removes the matching session before returning `Ended`. Subsequent words, levels, errors and terminal callbacks for that ID are discarded. The UI has a second matching-session guard. Cancellation intentionally produces no `Ended`.
- **Ordinary worker failures:** Thread creation failure posts a terminal step. Returned open errors unwind through the microphone guard. A successfully opened microphone that stops producing buffers is covered by the watchdog.
- **On-device recognition:** Both recognizer constructions check language and device support. The request requires on-device recognition before task creation. I found no explicit network fallback.
- **Usage keys:** Both nonempty string keys are checked before requesting permission. The live test verifies the missing-key condition before attempting Start.
- **Privacy:** Recognition errors retain the NSError domain and code. `Words`, `Step`, `Heard::Text` and the UI's `Ended` debug representations redact recognized text.
- **Unsafe sites:** I inspected sites 63–115 against the generated bindings and relevant SDK headers. The block signatures, nullable result pointers, retained captures, float-channel layout and stride calculation agree with the bindings at their current call sites. `given` has an unconstrained lifetime, but I found no current call that lets its borrowed reference escape.
- **Notifications and ownership:** The configuration-change callback posts a step without capturing or dropping the engine. Observer removal precedes engine field destruction. The platform does not synchronously wait for the worker, and the winit proxy posts through a channel and run-loop wakeup. I found no direct lock cycle or strong ownership cycle in the normal path.

## What requires a real run

- Whether tap removal drains an already executing callback before `endAudio`, task cancellation and engine destruction.
- Bluetooth startup, hardware disconnection during tap installation, native exceptions and notification-thread teardown.
- Actual microphone-indicator timing during Stop, cancellation, limits, hide and quit.
- iOS interruption recovery, category restoration and resumption of other applications' audio.
- On-device Vietnamese recognition, pause metadata and final-result behavior.
- Native resource retention across repeated starts, cancellations and route changes.

**Recommendation:** Hold step 2 until the microphone ownership and opening-timeout findings are resolved.

No builds, tests, application launches, permission requests, microphone access or source edits were performed. The checkout's `.claude/skills/review` was absent, so I used the supplied `AGENTS.md` review rules and the ADR directly.