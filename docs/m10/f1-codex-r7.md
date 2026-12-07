Codex r7 (F1): FAIL 6
1. Systemic: Signal<T> is Send; identity = slot+generation from thread-local runtime; dead fork signal from thread A moved to thread B aliases B's first fork signal. signal.rs:41, runtime.rs:696.
2. Architectural: suspended reads see the fork's disposal of a live node: runtime swaps logged node back only on mutation; dispose a live scope in a fork, then engine::live(|| owner.run(..)) → Scope::run liveness check sees dead → panic. scope.rs:42, runtime.rs:2175.
3. Systemic: engine::live(|| s.set(1)) in a cold frame: live value updated, effect queued; flush sees open cold log, clears queue even when suspended → effect misses change after rollback. runtime.rs:1299,1770.
4. Architectural: mailbox created during suspension: BOXES stores receiver in frame's Fresh vector; OPEN logs registration; rollback drops receiver → live send false. mailbox.rs:74,110, engine.rs:321.
5. Systemic: mailbox handler's signal write → effect panics at batch exit outside per-handler catch, before BOXES restored → all receivers dropped. mailbox.rs:143,157.
6. Systemic: reorder_with with panicking `to` → loan handle consumed, s.lent stays set → notes accumulate forever. virtual_list.rs:1155,590.
Nits: closure lint misses generic `F: Fn()` fields and keys allowlist on file+name only (process_state.rs:1299,1314); suspended create+dispose inflates counts (runtime.rs:715,2383).
