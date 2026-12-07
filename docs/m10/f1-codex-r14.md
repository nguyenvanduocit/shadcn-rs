# F1 Codex r14 — FAIL 7 + 2 nits (public PoCs run; full code: paseo get_agent_activity 1e069a51-2bfa-4c75-899c-72cdc481e78e limit 1)
1. escaped_id (arch): a ForkSlab whose init reads another piece skips begin → fork alloc uses live generation space → stale fork id reads later live entry (Some(2) vs None). engine.rs 301,305,953,1055,1067,2507,1918,959.
2. overlay_drops (systemic): ForkMap::drain boxes whole map; one panicking entry Drop skips the other 7 (1 vs 8). 753,2340,2468.
3. release_failures (systemic): run_when_live drops losing payload outside catch (1651/1657/1660) → payload-drop panic wins, later jobs discarded.
4. shutdown_release (arch): when_live queue in TLS; thread exit drops jobs uncalled (Views closed/wake lost). engine 1599, runtime 552, gui-tls 22, list/view 345/372/545.
5. release_order (systemic): reentrant run_releases breaks FIFO ([1,3,2]). 1599/1640/1651/1657.
6. overwrite_key (arch): fork insert keeps the new key, live keeps the old key → cold/live differ ((9,2) vs (4,2)). 690/694/698/678.
7. repeated_write (systemic perf): entry_mut clones live value before checking overlay: 1000 clones vs 1 (focus.rs 231/433 → engine 719/721).
Nits: ForkSlab::len/is_empty ignore fork region; harness accepts any string as the winner (engine.rs:3993).
