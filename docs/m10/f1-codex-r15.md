# F1 review r15 — Codex (paseo d1e84e3c-25ec-49fc-b0c0-919177253f41, get_agent_activity limit 1 for full repro code). FAIL, 5 IMPORTANT, all repros run.

1. ARCH — a user Drop runs inside restore. Draining an empty Fresh HashMap drops its app hasher; that Drop writes a new Rc<Marker> into a [Fork] COPY slot before the watch starts. Restore then drops the displaced handle → Marker::drop inside engine::frame::restore, tripwire silent. frame.rs:321 (drain order), engine.rs:1094 (map disposal), frame.rs:262 (watch start), frame.rs:412 (switch), engine.rs:829 (displaced handle dropped).
2. ARCH — public EngineKey::take() on a Fork(log) ForkMap installs a default with overlay None; next replace writes the base; rollback finds no overlay. Live row 1=7; in check: take, replace(2,9) → after: (None, Some(9)). engine.rs:697, 1239, 1314, 1431.
3. SYSTEMIC — unrelated disposal fault pins an untouched live owner. fork_drain boxes a clone of a plain [Fork] handle (OWNER: RefCell<Option<Rc<gui::Root>>>) into the batch; a Bomb in BOMBS faults → batch quarantined → Rc<Root> forgotten; dropping app's Rc leaves it alive. engine.rs:881, 2255; frame.rs:347, 192; component.rs:1739.
4. SYSTEMIC — a live Root dropped while the body unwinds inside a check loses its unmount: Root::drop's panicking branch unmounts immediately in the speculative world; rollback restores the instance; signal alive even after engine::shutdown(). component.rs:1742, 1850, 1872, 1365; runtime.rs:2389.
5. SYSTEMIC — Parts boxes a HashMap (K, V) tuple as one item; Key::drop panics, then V::drop runs during the tuple's unwind before the catch quarantines. engine.rs:1096; frame.rs:346.

Out of scope: release builds compile check_cold to a no-op (F2/F4).
