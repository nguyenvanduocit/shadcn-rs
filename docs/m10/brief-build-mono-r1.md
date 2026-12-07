You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library; crates gui <- primitives <- shadcn <- chatcn), uncommitted working tree on master.

STRICTLY READ-ONLY, with one exception for repro tests (below). Do not edit any other file, change git state, run cargo clean, or create extra target dirs. Prefix cargo with SHADCN_RS_AGENT=BUILD-MONO-REVIEW. Disk is tight, so build only what you need. Other agents are editing crates/gui/src/{app.rs,component.rs,interact.rs,observe.rs,window.rs,reactive,access,element.rs,compositor,gpu,layout,paint.rs} and crates/chatcn right now. If the build breaks briefly, wait and retry. Failures in those areas are not this round's (known: tests/dispatch_kinds catching_lives_in_the_engine fails on app.rs's uncommitted catches; not this change).

EVIDENCE. No finding may rest on reasoning alone. Every IMPORTANT finding must carry: (1) the code path, file:line for each step; (2) a repro test given in full, with inputs, expected and actual result; (3) a run of it with output pasted. You may create ONE file crates/gui/tests/repro_<your-tag>.rs (public API, feature `testing` available), run only that target, paste the output, and DELETE it before you finish. If it needs private API, give it as a unit test and mark "not run: needs private API". A finding without a repro is at most PLAUSIBLE. Performance findings need a measured number.

SCOPE. This task: cut compile-time monomorphization (build memory) with no behaviour change. Only the diff `git diff crates/gui/src/styled.rs crates/gui/src/engine/turn.rs`. IMPORTANT only if it is a real behaviour change, bug, or runtime performance problem inside that diff. Others: OUT-OF-SCOPE one line each, minor = NIT. Verdict PASS when no IMPORTANT.

USER CODE: app code that panics, re-enters the engine, is disposed while running or answers late is in scope. Code built to defeat the engine is not.

CLASS: tag each finding systemic / architectural / long-term / minor.

Review BUILD-MONO round 1 (first review). Files: crates/gui/src/styled.rs, crates/gui/src/engine/turn.rs.

Claims:
1. styled.rs props!/preset_props!: each setter's write is now a nested `fn write(s: &mut Style, v: $ty) { $body; }` item instead of a closure, so set()/capture() and Bindings::fixed/BoundWrite/CapturedValue are no longer instantiated per call site of a generic setter. Behaviour identical.
2. turn.rs: dispatch_own<R> now wraps `work` in an Option and calls a non-generic dispatch_erased(&mut dyn FnMut()) holding the former body; result is None iff work panicked; the first-panic arbiter, nesting (outer TELLING restored), THIS_TURN, flush_unbatched and field panic handling are unchanged.
3. Measured: chatcn symbols 2,496,039 -> 1,926,019; Bindings::fixed copies 266,209 -> 731; dispatch_own copies 238,680 -> 15,912; rlib 3.03 GB -> 2.15 GB.

Look for:
- Classes in docs/failure-classes.md touched (panic/unwind, re-entry, nested turn). Say which you probed.
- turn.rs: does a panic in work still leave out None and get raised exactly as before? Re-entrant dispatch (a turn inside a turn, turn_own nested) still restores the outer arbiter? Is the FnMut called at most once? Any case where `out` is Some but a panic was raised (e.g. flush_unbatched panics after work returned) and whether the caller semantics match the old code. Unwind safety of the AssertUnwindSafe on &mut dyn FnMut.
- styled.rs: any setter body that captured something from the method's scope (a closure could, a fn cannot) — would fail to compile, check it compiles; any `$body` whose value was used (the `;` discards it); semantics of Copy W, rebind/downcast identity in value.rs Mounted::rebind (BoundWrite<R,W> downcast now with W = fn item type: does rebinding the same setter still match? does it now match wrongly across different setters with the same value type?).
- Whether claim 3 is plausible.

You may run: cargo test -p gui --features testing --test dispatch_turn; cargo test -p gui --lib value:: ; cargo test -p gui --lib styled ; cargo clippy -p gui --lib.

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope, each with class, code path, repro code and output. Confirm your repro file is deleted. Be concise.
