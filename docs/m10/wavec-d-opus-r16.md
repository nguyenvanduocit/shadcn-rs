# Clip review r16 — Opus (a5d897936f6970aeb). FAIL 5, all repros run (full text in task output).
I1 ARCH: live ui_loop (window.rs:704-731) Said::Visible/Resized call environment setters outside turn → effects run bare (runtime.rs:1565 reach not dispatching). Also handler.chrome (app.rs:1708 raw chrome.set), focused, take_gesture, hand_gesture, renderer_lost outside turn. Only test Scenario::told wrapped. Root: entry list maintained by hand.
I2 ARCH: app setup() runs before FocusRoot exists, outside turn (app.rs:1806 vs 1808/234); ambient reads create a detached root (focus.rs:50) later replaced+disposed; setup effects subscribed to dead signals forever.
I3 ARCH: Pipeline::drop (app.rs:219-223) closes/forgets the window before root unmount → cleanups run outside turn in the last-turn's window (runtime.rs:558/586). Shutdown same.
I4 ARCH: Here keeps Rc<FocusRoot>; timers/effects of a closed window re-enter it (clock.rs:54/62, effect.rs:33) → read disposed signal → panic in another window's turn (runtime.rs:649); also pins the window.
I5 SYSTEMIC: FAULTS/HELD thread-wide (component.rs:1062-1065,1153,1677) → any held fault skips EVERY window's cold check, unbounded (deps-less render never reruns); Skipped silently ignored (app.rs:1105).
Plausible: Here(None) work runs in whatever window is current; Live::chrome writes engine signal outside commit.
Not judged: registry in primitives/shadcn, sealed writer beyond chrome, cost.
