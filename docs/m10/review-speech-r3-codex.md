2. **FIXED** — `crates/gui/src/compositor/input_log.rs:541–546,2911–2916`. Redaction covers any line containing `speech`, including quoted event names.

5. **FIXED** — `crates/gui/tests/speech.rs:192–195,208–220,333–348`. The referee checks Stop after every step, before time advances. A missing Stop can no longer be masked by timeout cancellation.