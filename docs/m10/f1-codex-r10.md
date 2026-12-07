Codex F1 r10 FAIL, 4 public PoCs run (code in get_agent_activity 6ac0cf1b):
1 drop_side: UNMADE keeps the fork-made value (snapshot engine.rs:1600/368, rollback 1910, state byte 1515); next live access remakes (1369) and drops it live (1274) → destructor writes live (19 vs 0).
2 retry_remake: registered publishes MADE (220) before remake (222); live init panics (1369) → next read fast path (217/243) returns discarded fork value 9.
3 shared_signal_read: arena exempt from read guard (213); Shared init reads fork-set signal via stand-in → fork 7 vs live 0 kept (1721).
4 failed_drain_result: keep ignores pending drain panic (1845/1806/1824); finish restores live (1910), unwinds (1937), result drops live (1720) → 19 vs 0.
Plausible: Shared-cell lint misses type alias. Nits: holder.rs:1385 gate only opening block; research analogy qualification (Vue discardEffects requeues).
Out: runtime.rs:2077 release clippy predates F1 (a3478f99).
