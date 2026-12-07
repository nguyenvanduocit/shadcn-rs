# F1 — fix round 10. Reviews r10: Codex FAIL 4 (all public PoCs run; /tmp/m10/f1-codex-r10.md), Opus FAIL 1 (PoC run) + P1 + nits.
Rules: /tmp/m10/rules.md, AGENTS.md. Edit/Write only. Cite evidence.
FIRST STEP: add every PoC below as a regression test (tests/fork_doom.rs) and show it fails.

## Root cause (one rule, owned by ColdFrame in engine.rs)
A value's lifecycle in a fork is not owned in one place: undo records hold fork-made values (Codex 1), slot state is published before init succeeds (Codex 2), the drain's order and panic handling decide separately what dies where (Codex 4, Opus I1), and the read guard has a hole for the reactive arena (Codex 3).
Rules:
R1. Everything a fork makes dies inside the fork. Before live state is restored, the drain drops — while the fork is still open — the result (unless kept), then every fork-made value in reverse order of making, and stand-ins LAST. It loops until a round makes nothing new; a stand-in made during the drain is reused, never remade (one stand-in per piece per fork, Opus I1). An undo record for a slot first made in the fork holds NO value: the fork's value is moved out into the drain, and rollback leaves the slot truly unset (Codex 1).
R2. Any panic while the fork is open (body or drain) means the result is not kept and is dropped inside the fork before restore; then the first panic resumes (Codex 4). Prefer the body's panic over a drain panic (Opus nit check_cold).
R3. A slot becomes MADE only after its init returns (OnceCell discipline: std OnceCell/LazyCell leave the cell uninitialised when init panics). A panicking init leaves it unset; the next touch runs init again (Codex 2).
R4. A Shared init reads no engine state, reactive values included: while a Shared init runs (live or in a fork), reading a reactive value (Signal/Computed get/with, tracked or untracked) panics in debug naming the piece. Creating handles stays allowed. Remove the blanket arena exemption at engine.rs:213 (Codex 3). Check shadcn/primitives Shared inits still pass.
Write R1–R4 into ADR-0028's round-10 section with evidence (ARIES: compensation records carry no after-image of rolled-back inserts; OnceCell/LazyCell poisoning semantics; Vue discardEffects requeue — qualify the research analogy as Codex nit asks).

## Also
- Shared-cell lint resolves types (Codex plausible + Opus P1, both): use the Types resolver (holds_cell / shares_cell_through) so aliases and wrappers (value/source.rs:573 HANDLE_WAITERS: Rc<Waiters> with RefCell inside) are caught. Fix or allowlist HANDLE_WAITERS with reason; check Wait::drop (source.rs:289-314) cannot run in a fork on a live Wait — if it can, make it [Fork]-safe.
- Counter lint gaps (Opus nit): non-literal steps, count-down, helper advance, Cell<Option<u64>>, NonZero*, aliases; stop flagging reads never stored back. Cheap ones now; list the rest in the ADR.
- holder.rs:1385: gate only the ColdFrame opening block so live registry assertions run in release.
- Unmade ForkSlab generations reset: note in ADR (inits are constant today) or keep the generation counter outside the unmade reset.
- Not F1: runtime.rs:2077 release clippy predates F1 (a3478f99) — fix it anyway since you're in release gating (a drop() of a type with Drop only in debug: use `let _ = marked;` or cfg).

## PoCs
Codex (one file):
use gui::engine::in_cold_frame; use std::{cell::{Cell, RefCell}, rc::Rc};
gui::engine_local! {
 [Fork] static SOURCE: Cell<u32> = Cell::new(0);
 [Fork] static COPY: Cell<u32> = { let value = SOURCE.get(); assert_ne!(value, 1, "live init failed"); Cell::new(value) };
 [Shared("signal handle")] static SIGNAL: gui::Signal<u32> = gui::Signal::new(0);
 [Shared("immutable snapshot")] static VALUE: u32 = SIGNAL.with(|s| s.get());
 [Fork] static WRITES: Cell<u32> = Cell::new(0);
 [Fork] static OWNED: RefCell<Option<Rc<OnDrop>>> = RefCell::new(Some(Rc::new(OnDrop(SOURCE.get()))));
}
struct OnDrop(u32); impl Drop for OnDrop { fn drop(&mut self) { if self.0 == 19 { WRITES.set(self.0); } } }
#[test] fn retry_remake() { in_cold_frame(|| { SOURCE.set(9); assert_eq!(COPY.get(), 9); }); SOURCE.set(1); assert!(std::panic::catch_unwind(|| COPY.get()).is_err()); SOURCE.set(2); assert_eq!(COPY.get(), 2); }
#[test] fn shared_signal_read() { let result = std::panic::catch_unwind(|| in_cold_frame(|| { SIGNAL.with(|s| s.set(7)); assert_eq!(SIGNAL.with(|s| s.get()), 7); VALUE.with(|v| *v) })); assert!(result.is_err(), "accepted fork value {result:?}, live value {}", VALUE.with(|v| *v)); }
#[test] fn drop_side() { WRITES.set(0); in_cold_frame(|| { SOURCE.set(19); OWNED.with(|_| ()); }); OWNED.with(|_| ()); assert_eq!(WRITES.get(), 0); }
gui::engine_local! { [Fresh] static PENDING: RefCell<Vec<Explodes>> = RefCell::default(); }
struct Explodes; impl Drop for Explodes { fn drop(&mut self) { panic!("drain failed"); } }
#[test] fn failed_drain_result() { WRITES.set(0); let failed = std::panic::catch_unwind(|| in_cold_frame(|| { PENDING.with_borrow_mut(|v| v.push(Explodes)); OnDrop(19) })); assert!(failed.is_err()); assert_eq!(WRITES.get(), 0); }
(Observed: drop_side 19 vs 0; shared_signal_read Ok(7) vs live 0; retry_remake 9 vs 2; failed_drain_result 19 vs 0. Note: with R4, VALUE's init reading SIGNAL panics live too — adapt shared_signal_read to assert the debug panic names VALUE.)

Opus:
#![cfg(debug_assertions)]
use gui::engine::in_cold_frame; use std::cell::RefCell; use std::sync::atomic::{AtomicU32, Ordering};
static INITS: AtomicU32 = AtomicU32::new(0); static SAME: AtomicU32 = AtomicU32::new(0); static DIFF: AtomicU32 = AtomicU32::new(0);
gui::engine_local! {
 [Shared("a handle")] static NODE: gui::Signal<u32> = { INITS.fetch_add(1, Ordering::Relaxed); gui::Signal::new(7) };
 [Fresh] static PENDING2: RefCell<Vec<Holder>> = RefCell::new(Vec::new());
}
struct Holder(gui::Signal<u32>);
impl Drop for Holder { fn drop(&mut self) { if NODE.with(|s| *s) == self.0 { SAME.fetch_add(1, Ordering::Relaxed); } else { DIFF.fetch_add(1, Ordering::Relaxed); } } }
#[test] fn one_stand_in_per_fork_through_its_drain() { std::thread::spawn(|| { in_cold_frame(|| { let h = NODE.with(|s| *s); PENDING2.with_borrow_mut(|p| p.push(Holder(h))); }); assert_eq!(INITS.load(Ordering::Relaxed), 1); assert_eq!(DIFF.load(Ordering::Relaxed), 0); }).join().unwrap(); }
(Observed: inits 2 same 0 diff 1.)

Files others edit now: scroll (compositor/*, window.rs, app.rs input loop, paint.rs mount_scrollers, list/virtual_list.rs), clip (clip.rs, interact.rs, compositor/mod.rs hover, paint.rs texts). Both are under review right now; targeted edits only.
Checks: fail-without for each (targeted revert); fmt own files; clippy gui/gui-tls/primitives/shadcn --all-targets -D warnings and release clippy -p gui; gui lib plain + GUI_COLD_CHECK=1; release lib; fork_doom; process_state; doc reactive; primitives; shadcn.
Report: per item change + test + fails-without, files, command results, anything left.
