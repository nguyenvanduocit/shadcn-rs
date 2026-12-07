Codex F1 r11 FAIL (5 public PoCs run; full code via get_agent_activity b4132779):
1 drain_error: drain replaces saved value with Box<()> (engine.rs:1995) before calling fallible Fresh init hook (1999/1394); panic skips restore (2003) → put_back wrong type (1351); drain panic masks body panic (1959). Observed ("drain failed",0) vs ("body failed",42).
2 borrowed_at_close / borrowed_stand_in: Root::cold() guard (component.rs:1482) dropped inside EngineKey::with: Fork borrow (116) blocks unset (1569) → fork value survives (9 vs 1); Shared stand-in Rc held (306) outlives fork end (1931/2027) → destructor writes live (88 vs 1).
3 result_before_stand_in: after queued destructor panic (1970), settle tears down stand-ins (1905/1932) before result dropped (1949) → result's drop can't reach its stand-in (panic at 199).
4 liveness: R4 guards Signal::slot only; is_alive reads arena unchecked (signal.rs:175, runtime.rs:527) → Shared init sees fork-disposed liveness: Ok(false) vs live true.
Out: release clippy components.rs:8 / sources.rs:674 predate (a3478f99, de6df250).
