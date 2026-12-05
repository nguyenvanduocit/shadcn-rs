# Engine lane launch brief, 2026-12-05 (engineering-manager)

Engine debt is 44 open systemic/architectural issues (D115). About 20 are style, verdict and API ergonomics
(291, 308, 311, 312, 314, 467, 473-475, 290, 258, 362, 363): they are port or POST-RELEASE work, not engine.
The engine ones group into three tasks. Two run now; the third waits.

## 1. EPHYRA-FIX (finish, r3 of 3, final round) - launch a FRESH engineer first
State: no edits since 2026-12-04 12:47; no live agent; r2 work is uncommitted (reactive/*, gui-pbt tests, input_log.rs, list/view.rs).
Do, in order:
1. Delete both `DBG_RT` debug blocks in crates/gui/src/reactive/runtime.rs (about l.2054 and l.2160-2168). This clears issue #500
   (clippy::indexing_slicing on `rt.links[l]`). Do not rewrite them as `.get()`; they are debug-only and go.
2. Run the touched tests only: reactive unit tests, `cargo test -p gui-pbt` repros for issues 434-436, 438, 439 (un-ignore the fixed ones), input_log and Selection tests.
3. `tools/check.sh` must pass (clippy included). One verify-only review (kept reviewer reruns its repros). Commit the task. Close issues. No new hunt.
Cap stays 3. If r3 does not converge, the remaining bug goes to the architect, not to r4.
Claims: existing (crates/gui-pbt, compositor/input_log.rs, list/view.rs, reactive).

## 2. GUI-SHOW-DEDUP (start now, r0 of 3)
Scope: issues 309, 370, 407, 454, 465, 470, 472 (show / dynamic_view / each lose updates when the condition, key or items come from a Computed
that re-ran to an equal value over the same source) and 288 (Callback::eq always true; decide ptr_eq). Engine lane per AGENTS.md.
Claims now: crates/gui/src/component/control.rs, crates/gui/src/component/control.
Reactive files are claimed by EPHYRA-FIX until it commits. Phase A (no reactive edits): research note
docs/research-2026-12-05-show-dedup.md (Solid createMemo equality, Leptos #4457, Vue computed stabilisation; refx class first), red failure-class tests
per shape in control/tests.rs (one per repro in the issues, plus chatcn B12 stalled-branch shape), generator edit (component structure generator
adds an equal-valued Computed condition/key). Phase B: after EPHYRA-FIX is done, `guard.py claim GUI-SHOW-DEDUP crates/gui/src/reactive`
(ask the engineering-manager if it still overlaps), then the fix at the owner of the invariant (likely the equal-value dedup and effect
rescheduling in reactive, not a patch in show). Codex + Claude review, one hunt, then verify only. Done = chatcn workarounds removable (note them in the issue closure, do not edit chatcn now).

## 3. Queued, not started
- ENGINE-COST (R6 first): 83, 73, 271, 124, 249, 250, 293, 310. Start after `score.py --measure` run and GUI-SHOW-DEDUP phase B.
- ENGINE-FAULT: 20, 27, 15, 19, 21, 138, 176, 61. Start when a slot frees; none blocks release criteria on its own.
