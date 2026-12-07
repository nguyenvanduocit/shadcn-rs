# Clip review r17 hunt — Opus (a70d6615e5b4dd133). FAIL 2, run (full code in task output).
I1 SYSTEMIC: Entered::drop restores a saved Rc window without checking it is open; cx::forget only clears the current one (focus.rs:100,116-118,125-129,373). A window closed inside another window's scheduled effect (Here::run_in turn.rs:533-538) is put back current; then every outside in_turn (turn.rs:87-92) opens a turn of the closed window; effects made at top never run (Here::run filters closed).
I2 ARCH: dispose_effects takes the effect list once (focus.rs:406-407); a cleanup's Effect::new (effect.rs:56) pushes to the emptied list; window.close (focus.rs:357) drops work.effects without disposing → leaked effect.
Plausible: close nested in another turn returns Ok though a cleanup panicked (app.rs:345-351); KEPT_CLOSURES text lint misses generic fields/aliases and primitives/shadcn (tooltip.rs:175,205 closers maybe run in another tooltip's window).
NIT: in_turn with no turn picks the last top-level window (arbitrary in multi-window).
Held: arbiter, held bindings, timers in close turn.
