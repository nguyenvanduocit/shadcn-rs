Codex F1 r12 FAIL (5 public PoCs run; full code via get_agent_activity ff681e05):
1 (arch) outer_borrow: fork opened inside EngineKey::with (engine.rs:121); Fresh entry swaps (1484); teardown taken fails (507), restore borrow_mut fails (483), caught (2194) → live value lost: 9 vs 42.
2 (systemic) late_failure: T3 checks `first` (2053) before draining work queued by the last stand-in's destructor (2056); T4 restores (2064), result returned with panic (2073), dropped live → 88 vs 1.
3 (arch) early_init: entry publishes cold (1970), enters in registration order (1988); a Fresh init at entry (1484) writes a Fork piece not yet snapshotted (1510) → empty fork changes live: 2 vs 1.
4 (systemic) map_keys: ForkMap::note clones key into seen and undo (635/637); T1 drains values only (656); T4 clears cold (2181) before rollback consumes log (664) → key destructors call_out live (1359): 2 vs 0.
5 (systemic) aggregate_read: reactive::graph() reads counts via unchecked arena access (trace.rs:72, runtime.rs:527/712) → Shared init sees fork count: fork 1 vs live 0.
Plausible: T3 checks verdict only before first stand-in (2045); drop_fork during T3 + T4 reset (2184) → doomed result returned.
Nit: engine.rs:35 doc order wrong.
Out: app.rs:1184 HANDLE_COMPARES raw thread_local (scroll) flagged by process_state.
