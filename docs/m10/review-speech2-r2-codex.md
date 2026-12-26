1. **ACCEPTABLE** — `listener.rs:447–449, 478–481, 497–502`. Cancellation gates the tap and checks both sides of engine startup. A native start already in flight can still complete.

2. **NOT FIXED** — `listener.rs:217–225, 478–481`. The tap can read `wanted == id`, be suspended, then resume and append after Stop or Cancel clears the permit. Asynchronous hardware closure itself is acceptable.

3. **NOT FIXED** — `listener.rs:204–210, 392, 481–483`, `recognizer.rs:235–238, 259–262`. Sound can transition the session to `Listening` before recognition-task creation returns. If creation hangs, `Slow` is ignored and the worker cannot execute `look()`.

4. **FIXED** — `window.rs:3745–3754`, `recognizer.rs:206–209`, `listener.rs:92–102, 112–124, 155–182`. Start checks visibility and registers observers synchronously.

5. **FIXED** — `listener.rs:453–461, 496–500, 517–520, 861–869`. Both formats are validated, and acquisition, tap installation and startup exceptions are contained.

6. **FIXED** — `listener.rs:644–662`. The guard exists only after category acquisition succeeds, and deactivation requires successful activation.

**IMPORTANT regression introduced by the fixes — YES.** `listener.rs:333–339, 430–434, 473–493`. A configuration change triggers reopen for session A. The worker removes the old tap and opens the replacement using the same session ID. An outstanding old-tap callback subsequently checks `wanted`, still sees A, and can append stale audio or revoke the replacement microphone’s permit at its old limit. The former per-microphone gate distinguished these attempts. This ordering depends on tap removal allowing an outstanding callback to continue.