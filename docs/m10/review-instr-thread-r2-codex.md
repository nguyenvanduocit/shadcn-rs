# INSTR-THREAD r2 — PASS

- **FIXED.** I recreated the r1 cross-thread read from the brief and ran it on Apple silicon. The second thread got `None`, and the starting thread could still read after getting the counter back. [Thread check](../../crates/gui/src/instructions.rs#L97)
- PoC output `scope=this thread, user and kernel, owner=1846, other=None, back_on_owner=81866`.
- PoC result `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s`.
- Filtered `gui` `instructions::` tests passed 4/4. The `gui-display` `sites` target passed 8/8 and now inventories site 21 as one declaration and zero unsafe blocks. [Site inventory](../../crates/gui-display/tests/sites.rs#L12)
- No IMPORTANT findings. Site 21 met the ADR-0029 rules. I checked the process fallback by inspection because this host selected the thread path. [FFI declaration](../../crates/gui-display/src/counts.rs#L13) · [Process fallback](../../crates/gui/src/instructions.rs#L107)
- Deleted `crates/gui/tests/poc_instr_thread_r2.rs`.
